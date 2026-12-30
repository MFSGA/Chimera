//! Desktop adapters and composition for the shared diagnosis.
use crate::client::ChimeraClient;
use chimera_config::application::ChimeraAppConfig;
use chimera_contracts::core_version::CoreVersionReader;
use chimera_core::logs::CoreLogStore;
use chimera_core::logs::RedbCoreLogStore;
use chimera_diagnose::{
    Action, Event, Step,
    archive::Archive,
    report::{CoreInfo, PageCapabilities, Report},
};
use chimera_paths::PathResolver;

use std::{path::PathBuf, time::Duration};

fn home() -> Option<String> {
    dirs::home_dir().map(|path| path.to_string_lossy().into_owned())
}
fn initial_report((prefix, suffix): (String, String), page: PageCapabilities) -> Report {
    let mut report = Report {
        prefix,
        suffix,
        ..Default::default()
    };
    report.page(page);
    let build =
        serde_json::to_value(&*crate::consts::BUILD_INFO).expect("build metadata serializes");
    report.build(
        build
            .as_object()
            .expect("build metadata is an object")
            .iter()
            .map(|(key, value)| (key.clone(), value.as_str().unwrap_or_default().to_owned())),
    );
    report
}
fn core_from_config(
    paths: &PathResolver,
    runtime: &tokio::runtime::Handle,
    report: &mut Report,
) -> Result<(), String> {
    let file = std::fs::File::open(paths.application_config_path()).map_err(|e| e.to_string())?;
    let config: ChimeraAppConfig = serde_yaml::from_reader(file).map_err(|e| e.to_string())?;
    let version = runtime.block_on(
        chimera_os::core_version::SidecarCoreVersionReader::new(std::sync::Arc::new(
            crate::adapters::core_version::TauriCoreVersionExecutableSource,
        ))
        .read(config.core),
    );
    add_core(report, config.core, version.map_err(|e| e.to_string()))
}
fn add_core(
    report: &mut Report,
    core: chimera_config::application::ClashCore,
    version: Result<String, String>,
) -> Result<(), String> {
    let error = version.as_ref().err().cloned();
    report.core(CoreInfo {
        name: core.binary_name().into(),
        version: version.ok(),
        error: error.clone(),
    });
    error.map_or(Ok(()), Err)
}

/// Refreshes only the parent PID. The reporter remains responsive on its UI thread.
fn wait_for_parent(parent_pid: u32, fraction: &mut dyn FnMut(f32)) {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
    if parent_pid == 0 {
        return;
    }
    let pid = Pid::from_u32(parent_pid);
    let mut system = System::new();
    loop {
        system.refresh_processes_specifics(
            ProcessesToUpdate::Some(&[pid]),
            true,
            ProcessRefreshKind::nothing(),
        );
        if system.process(pid).is_none() {
            break;
        }
        fraction(0.);
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// Called on a blocking thread; all consumers use this same ordered run.
pub fn diagnose(
    paths: &PathResolver,
    client: Option<ChimeraClient>,
    page: PageCapabilities,
    around: (String, String),
    parent_pid: u32,
    with_archive: bool,
    mut sink: impl FnMut(Event),
) {
    let runtime = tokio::runtime::Handle::current();
    let mut steps: Vec<(Step, Action<'_>)> = vec![
        (
            Step::Host,
            Box::new(|_, report, _| {
                let host = chimera_diagnose::host::collect_host_info();
                let error = host.gpu_error.clone();
                report.host(&host);
                error.map_or(Ok(()), Err)
            }),
        ),
        (
            Step::Webview,
            Box::new(|_, report, _| {
                let webview = crate::window::collect_webview_info();
                let error = webview.version_error.clone();
                report.webview(webview);
                error.map_or(Ok(()), Err)
            }),
        ),
        (
            Step::Core,
            Box::new(|_, report, _| {
                if let Some(client) = &client {
                    let core = client.get_app_config().map_err(|e| e.to_string())?.core;
                    add_core(
                        report,
                        core,
                        runtime
                            .block_on(client.get_core_version(core))
                            .map_err(|e| e.to_string()),
                    )
                } else {
                    core_from_config(paths, &runtime, report)
                }
            }),
        ),
    ];
    if with_archive {
        steps.push((
            Step::AppLogs,
            Box::new(|archive, report, fraction| {
                archive.as_mut().ok_or("Archive unavailable")?.app_logs(
                    paths.app_logs_dir().as_std_path(),
                    report,
                    fraction,
                )
            }),
        ));
        steps.push((
            Step::CoreLogs,
            Box::new(|archive, report, fraction| {
                let export = if let Some(client) = &client {
                    runtime
                        .block_on(client.export_core_logs(home()))
                        .map_err(|e| e.to_string())?
                } else {
                    wait_for_parent(parent_pid, fraction);
                    let mut store = RedbCoreLogStore::open_for_export(
                        paths.app_logs_dir().join("core").into_std_path_buf(),
                    )
                    .map_err(|e| e.to_string())?;
                    store.export(home()).map_err(|e| e.to_string())?
                };
                chimera_rpc::commands::archive::write_core(archive, report, export, fraction)
            }),
        ));
    }
    let archive = with_archive.then(|| Archive::new(paths.app_logs_dir().as_std_path(), home()));
    let mut started = std::time::Instant::now();
    let mut current = None;
    chimera_diagnose::run(steps, initial_report(around, page), archive, |event| {
        // Useful for CLI measurements and debugging; never log collected content.
        if let Event::Progress { step, fraction } = &event {
            if current != Some(*step) {
                current = Some(*step);
                started = std::time::Instant::now();
            }
            if *fraction == 1. {
                tracing::debug!(
                    ?step,
                    elapsed_ms = started.elapsed().as_millis(),
                    "diagnosis step"
                );
            }
        }
        sink(event);
    });
}

/// Local-only report. No archive unless explicitly requested.
pub async fn collect(
    client: ChimeraClient,
    page: PageCapabilities,
    with_archive: bool,
) -> anyhow::Result<(String, Option<PathBuf>)> {
    let paths = crate::host_paths::current()?;
    tokio::task::spawn_blocking(move || {
        let mut finished = None;
        diagnose(
            &paths,
            Some(client),
            page,
            Default::default(),
            0,
            with_archive,
            |event| {
                if let Event::Finished {
                    environment,
                    archive,
                    ..
                } = event
                {
                    finished = Some((environment, archive));
                }
            },
        );
        let (environment, archive) =
            finished.ok_or_else(|| anyhow::anyhow!("diagnosis did not finish"))?;
        let environment =
            chimera_config::redact::redact_text(&environment, home().as_deref()).into_owned();
        Ok((environment, archive))
    })
    .await?
}
