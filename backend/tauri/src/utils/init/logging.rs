use crate::{config::core::Config, utils::profiling::Profilers};
use chimera_config::application::LoggingLevel;
use chimera_paths::PathResolver;
use snafu::ResultExt as _;
#[cfg(debug_assertions)]
use std::io::IsTerminal;
use std::{
    fs,
    io::{self, Write},
    path::PathBuf,
    sync::{
        Arc, OnceLock,
        mpsc::{self, Sender},
    },
    thread,
};
use tracing::error;
use tracing_appender::{
    non_blocking::{NonBlocking, NonBlockingBuilder, WorkerGuard},
    rolling::{RollingFileAppender, Rotation},
};
use tracing_log::log_tracer;
use tracing_subscriber::fmt::MakeWriter as _;
use tracing_subscriber::{EnvFilter, Layer as _, filter, fmt, layer::SubscriberExt, reload};

#[derive(Debug, snafu::Snafu)]
pub(crate) enum Error {
    #[snafu(display("failed to create logging directory {}", path.display()))]
    CreateDirectory {
        path: PathBuf,
        source: std::io::Error,
    },
    #[snafu(display("failed to start logging thread"))]
    StartReloadThread { source: std::io::Error },
    #[snafu(display("failed to create log writer in {}", path.display()))]
    CreateWriter {
        path: PathBuf,
        source: tracing_appender::rolling::InitError,
    },
    #[snafu(display("failed to install log tracer"))]
    InstallLogTracer { source: log::SetLoggerError },
    #[snafu(display("failed to install tracing subscriber"))]
    InstallSubscriber {
        source: tracing::subscriber::SetGlobalDefaultError,
    },
}

// Bridge the existing effect adapter to the same sender returned by init.
// Remove this slot once the effects owner takes the sender directly.
static LOGGER_RELOAD: OnceLock<Sender<ReloadSignal>> = OnceLock::new();

#[derive(Debug)]
pub enum ReloadSignal {
    Reload(Option<LoggingLevel>, Option<usize>),
    StartupFailure { detail: String, done: Sender<()> },
    Finish(Sender<()>),
}

/// Acknowledges startup failure records and pre-Tauri logging cleanup.
pub(crate) struct LoggingShutdown(pub Sender<ReloadSignal>);

impl LoggingShutdown {
    pub(crate) fn record_startup_failure(&self, detail: String) {
        let (done, completed) = mpsc::channel();
        if self
            .0
            .send(ReloadSignal::StartupFailure { detail, done })
            .is_ok()
        {
            let _ = completed.recv();
        }
    }

    /// Pre-Tauri failures have no event loop to keep responsive while flushing.
    pub(crate) fn finish_blocking(&self) {
        let (done, completed) = mpsc::channel();
        if self.0.send(ReloadSignal::Finish(done)).is_ok() {
            let _ = completed.recv();
        }
    }
}

/// The worker and the synchronous failure path must append to the same
/// rolling file. The appender's MakeWriter handles rotation for both.
#[derive(Clone)]
struct FileLogWriter(Arc<RollingFileAppender>);

impl Write for FileLogWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.make_writer().write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.make_writer().flush()
    }
}

// Fields drop in order. Drain the queue before releasing the direct writer.
struct FileAppenderGuard {
    _worker: WorkerGuard,
    direct: FileLogWriter,
}

impl FileAppenderGuard {
    /// WorkerGuard's Drop has a bounded flush. Record this fatal startup event
    /// synchronously on the reload thread so that bound cannot lose its cause.
    fn record_startup_failure(&mut self, detail: &str) -> std::io::Result<()> {
        let writer = self.direct.clone();
        let subscriber = fmt::Subscriber::builder()
            .json()
            .with_ansi(false)
            .with_writer(move || writer.clone())
            .finish();
        tracing::subscriber::with_default(subscriber, || {
            tracing::error!(error = detail, "application startup failed");
        });
        self.direct.flush()
    }
}

/// Keep Chimera's daily *.app.log files and max_files policy. Its runtime
/// effect still supplies a count only, without a size-based rotation policy.
fn file_log_writer(log_dir: PathBuf, max_files: usize) -> Result<FileLogWriter, Error> {
    let writer = RollingFileAppender::builder()
        .filename_prefix("clash-chimera")
        .filename_suffix("app.log")
        .rotation(Rotation::DAILY)
        .max_log_files(max_files)
        .build(&log_dir)
        .context(CreateWriterSnafu { path: log_dir })?;
    Ok(FileLogWriter(Arc::new(writer)))
}

fn get_file_appender(
    logs_dir: PathBuf,
    max_files: usize,
) -> Result<(NonBlocking, FileAppenderGuard), Error> {
    let writer = file_log_writer(logs_dir, max_files)?;
    let (appender, worker) = NonBlockingBuilder::default()
        .buffered_lines_limit(4096)
        .finish(writer.clone());
    Ok((
        appender,
        FileAppenderGuard {
            _worker: worker,
            direct: writer,
        },
    ))
}

/// Sets the app's own crates to `level` and everything else to warn.
///
/// The directives spell the level through [`filter::LevelFilter`], which
/// `tracing` always parses back. The config spells `Silent` as `silent`, which
/// `tracing` rejects, and a directive that does not parse panics the reload
/// thread after the setting is already saved.
fn app_filter(level: LoggingLevel) -> EnvFilter {
    let level = filter::LevelFilter::from(level);
    EnvFilter::builder()
        .with_default_directive(
            std::convert::Into::<filter::LevelFilter>::into(LoggingLevel::Warn).into(),
        )
        .from_env_lossy()
        .add_directive(
            format!("chimera={level}")
                .parse()
                .expect("the static crate name and LevelFilter form a valid directive"),
        )
        .add_directive(
            format!("chimera_lib={level}")
                .parse()
                .expect("the static crate name and LevelFilter form a valid directive"),
        )
        .add_directive(
            format!("clash_chimera={level}")
                .parse()
                .expect("the static crate name and LevelFilter form a valid directive"),
        )
}

/// initial instance global logger, returning the channel that reloads it; the
/// trace profiler, when compiled in, joins the subscriber here
pub fn init(
    profilers: &mut Profilers,
    paths: &PathResolver,
) -> Result<(Sender<ReloadSignal>, chimera_jobs::LogCapture), Error> {
    let jobs = crate::client::jobs::capture();
    let log_dir = paths.app_logs_dir();
    fs::create_dir_all(&log_dir).context(CreateDirectorySnafu {
        path: log_dir.as_std_path(),
    })?;
    // This is intended to capture config loading errors
    let (log_level, log_rotation) = (LoggingLevel::Debug, 7);
    let (filter, filter_handle) = reload::Layer::new(app_filter(log_level));

    // register the logger
    let (appender, _guard) = get_file_appender(log_dir.clone().into_std_path_buf(), log_rotation)?;
    let (file_layer, file_handle) = reload::Layer::new(
        fmt::layer()
            .json()
            .with_writer(appender)
            .with_current_span(true)
            .with_line_number(true)
            .with_file(true),
    );

    // spawn a thread to handle the reload signal
    let (sender, receiver) = mpsc::channel::<ReloadSignal>();
    let paths = paths.clone();
    thread::Builder::new()
        .name("logging-reload".into())
        .spawn(move || {
            let mut _guard = _guard; // just hold here to keep the file open
            let mut current_rotation = log_rotation;
            while let Ok(signal) = receiver.recv() {
                let (level, rotation) = match signal {
                    ReloadSignal::Reload(level, rotation) => (level, rotation),
                    ReloadSignal::StartupFailure { detail, done } => {
                        if let Err(error) = _guard.record_startup_failure(&detail) {
                            eprintln!("failed to flush startup error to disk: {error}");
                        }
                        let _ = done.send(());
                        continue;
                    }
                    ReloadSignal::Finish(done) => {
                        drop(_guard);
                        // Concurrent finish calls must only observe disconnect
                        // after the worker has drained its queue.
                        drop(receiver);
                        let _ = done.send(());
                        return;
                    }
                };
                if let Some(level) = level {
                    filter_handle
                        .reload(app_filter(level))
                        .expect("the global subscriber outlives its logging reload thread");
                }

                // Rebuilding the writer opens a new file, so an unchanged rotation
                // (such as the startup effect replaying the defaults) keeps the
                // current one.
                if let Some(rotation) = rotation.filter(|r| *r != current_rotation) {
                    let (appender, guard) =
                        match get_file_appender(paths.app_logs_dir().into_std_path_buf(), rotation)
                        {
                            Ok(x) => x,
                            Err(e) => {
                                error!("failed to create file appender: {}", e);
                                continue;
                            }
                        };
                    if let Err(e) = file_handle.modify(|layer| *layer.writer_mut() = appender) {
                        error!("failed to modify file appender: {}", e);
                        continue;
                    }
                    _guard = guard;
                    current_rotation = rotation;
                }
            }
        })
        .context(StartReloadThreadSnafu)?;

    // The terminal and file share the reloadable application filter.
    #[cfg(debug_assertions)]
    let terminal_layer = fmt::Layer::new()
        .with_ansi(std::io::stdout().is_terminal())
        .compact()
        .with_target(false)
        .with_file(true)
        .with_line_number(true)
        .with_writer(std::io::stdout);

    #[cfg(debug_assertions)]
    let file_layer = file_layer.and_then(terminal_layer);

    let subscriber = tracing_subscriber::registry()
        .with(file_layer.with_filter(filter))
        .with(jobs.layer())
        .with(profilers.trace_layer(log_dir.as_std_path()));

    let installed = (|| {
        log_tracer::LogTracer::init().context(InstallLogTracerSnafu)?;
        tracing::subscriber::set_global_default(subscriber).context(InstallSubscriberSnafu)
    })();
    if let Err(error) = installed {
        LoggingShutdown(sender).finish_blocking();
        return Err(error);
    }
    // Publish before returning so the first configuration refresh cannot
    // race thread startup. Global subscriber installation is process-unique.
    let _ = LOGGER_RELOAD.set(sender.clone());
    Ok((sender, jobs))
}

pub fn refresh_logger(
    (level, max_files): (Option<LoggingLevel>, Option<usize>),
) -> anyhow::Result<()> {
    let sender = LOGGER_RELOAD
        .get()
        .ok_or_else(|| anyhow::anyhow!("no logger channel"))?;
    sender
        .send(ReloadSignal::Reload(level, max_files))
        .map_err(|_| anyhow::anyhow!("logging reload thread has stopped"))
}

/// Only after init_config has settled the migrated legacy projection.
pub(crate) fn refresh_from_config() {
    let config = Config::verge();
    let log_level = config.latest().get_log_level();
    let log_max_files = config.latest().max_log_files;
    if let Err(error) = refresh_logger((Some(log_level), log_max_files)) {
        tracing::warn!(%error, "failed to update migrated logger settings");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chimera_logging::{FsLogFiles, LogFiles};

    #[test]
    fn logging_init_reports_the_unwritable_directory_before_installing_globals() {
        let directory = tempfile::tempdir().unwrap();
        let paths = PathResolver::with_base_dirs(
            directory.path().join("config").try_into().unwrap(),
            directory.path().join("data").try_into().unwrap(),
        );
        let logs = paths.app_logs_dir();
        fs::create_dir_all(logs.parent().unwrap()).unwrap();
        fs::write(&logs, b"not a directory").unwrap();
        let error = init(&mut Profilers::default(), &paths).err().unwrap();
        assert!(matches!(error, Error::CreateDirectory { path, .. } if path == logs.as_std_path()));
        assert_eq!(fs::read(&logs).unwrap(), b"not a directory");
    }

    #[test]
    fn startup_failure_is_on_disk_before_the_logging_guard_drops() {
        let dir = tempfile::tempdir().unwrap();
        let (_appender, mut guard) = get_file_appender(dir.path().into(), 3).unwrap();
        guard
            .record_startup_failure("setup -> application.yaml -> line 18 column 7")
            .unwrap();
        let catalog = FsLogFiles::new(dir.path().into(), "clash-chimera".into())
            .catalog()
            .unwrap();
        let content = fs::read_to_string(dir.path().join(&catalog[0].name)).unwrap();
        let record: serde_json::Value = serde_json::from_str(content.trim()).unwrap();
        assert_eq!(
            record["fields"]["error"],
            "setup -> application.yaml -> line 18 column 7"
        );
        assert_eq!(record["level"], "ERROR");
    }

    /// Every level the settings offer, `silent` included, sets all of the
    /// app's own crates to the level `tracing` knows it by.
    #[test]
    fn app_filter_sets_the_app_crates_to_every_configured_level() {
        for (level, spelled) in [
            (LoggingLevel::Silent, "off"),
            (LoggingLevel::Trace, "trace"),
            (LoggingLevel::Debug, "debug"),
            (LoggingLevel::Info, "info"),
            (LoggingLevel::Warn, "warn"),
            (LoggingLevel::Error, "error"),
        ] {
            let filter = app_filter(level).to_string();
            let directives: Vec<_> = filter.split(',').collect();
            for target in ["chimera", "clash_chimera", "chimera_lib"] {
                let expected = format!("{target}={spelled}");
                assert!(directives.contains(&expected.as_str()), "{filter}");
            }
        }
    }

    #[test]
    fn file_appender_uses_injected_directory() {
        let temp = tempfile::tempdir().unwrap();
        let log_dir = temp.path().join("only-these-logs");
        fs::create_dir_all(&log_dir).unwrap();

        let (mut writer, guard) = get_file_appender(log_dir.clone(), 7).unwrap();
        writer.write_all(b"injected-log-root\n").unwrap();
        drop(writer);
        drop(guard);

        let log_files: Vec<_> = fs::read_dir(&log_dir)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        assert!(log_files.iter().any(|path| {
            fs::read(path).is_ok_and(|bytes| {
                bytes
                    .windows(b"injected-log-root".len())
                    .any(|part| part == b"injected-log-root")
            })
        }));
        assert!(!temp.path().join("logs").exists());
    }

    // The subscriber is process-global. Run it in a fresh test binary so the
    // other tests never inherit its filters, log directory or shutdown state.
    #[tokio::test]
    async fn startup_reload_and_shutdown_flush_the_live_writer() {
        const CHILD: &str = "CHIMERA_TEST_STARTUP_LOGGING";
        const TEST: &str =
            "utils::init::logging::tests::startup_reload_and_shutdown_flush_the_live_writer";
        const VERIFIED: &str = "startup logging child checks completed";
        if std::env::var_os(CHILD).is_none() {
            let mut command = tokio::process::Command::new(std::env::current_exe().unwrap());
            let child = command
                .args(["--exact", TEST, "--nocapture"])
                .env(CHILD, "1")
                .env_remove("RUST_LOG")
                .kill_on_drop(true)
                .output();
            let output = tokio::time::timeout(std::time::Duration::from_secs(15), child)
                .await
                .expect("logging subprocess failed to finish")
                .unwrap();
            // A renamed test can run zero cases and still exit successfully.
            assert!(
                output.status.success()
                    && String::from_utf8_lossy(&output.stdout).contains(VERIFIED),
                "{output:?}"
            );
            return;
        }

        let dir = tempfile::tempdir().unwrap();
        let paths = PathResolver::with_base_dirs(
            dir.path().join("config").try_into().unwrap(),
            dir.path().join("data").try_into().unwrap(),
        );
        let (reload, _jobs) = init(&mut Profilers::default(), &paths).unwrap();
        let shutdown = LoggingShutdown(reload);
        refresh_logger((Some(LoggingLevel::Silent), Some(3))).unwrap();
        // Failure acknowledgement also fences the preceding reload.
        shutdown.record_startup_failure("synthetic startup failure".into());
        tracing::error!(target: "chimera_lib", "filtered error");
        refresh_logger((Some(LoggingLevel::Info), None)).unwrap();
        shutdown.record_startup_failure("synthetic second failure".into());
        tracing::info!(target: "chimera_lib", "final buffered line");
        shutdown.finish_blocking();
        shutdown.finish_blocking();
        assert!(refresh_logger((Some(LoggingLevel::Debug), None)).is_err());

        let root = paths.app_logs_dir();
        let files = FsLogFiles::new(root.clone().into_std_path_buf(), "clash-chimera".into());
        let mut content = String::new();
        for file in files.catalog().unwrap() {
            content.push_str(&fs::read_to_string(root.join(file.name)).unwrap());
        }
        assert_eq!(
            content.matches("synthetic startup failure").count(),
            1,
            "{content}"
        );
        assert_eq!(
            content.matches("synthetic second failure").count(),
            1,
            "{content}"
        );
        assert!(!content.contains("filtered error"), "{content}");
        assert_eq!(
            content.matches("final buffered line").count(),
            1,
            "{content}"
        );
        assert!(!paths.app_config_dir().exists());
        println!("{VERIFIED}");
    }
}
