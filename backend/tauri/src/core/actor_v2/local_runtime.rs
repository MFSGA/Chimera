//! Host inputs for the shared runtime owner.
pub use chimera_core::actor_v2::local_runtime::LocalRuntimeHost;
use chimera_core::actor_v2::local_runtime::RuntimeHostInputs;

pub(crate) fn host_inputs(
    runtime_build: std::sync::Arc<chimera_core::client::runtime_build::RuntimeBuildService>,
) -> RuntimeHostInputs {
    RuntimeHostInputs {
        core_spec: super::local_host::core_spec,
        runtime_build,
        publish_legacy: crate::config::core::Config::publish_applied_runtime_legacy,
        legacy_clash_info: || {
            crate::config::core::Config::clash()
                .latest()
                .get_client_info()
        },
        legacy_transform_failure: |error, attempt_revision| {
            let transform = error.downcast_ref::<crate::enhance::TransformFailureError>()?;
            Some(chimera_core::client::runtime::RuntimeTransformFailure {
                attempt_revision,
                transform_uid: transform.transform_uid.clone(),
                scope_uid: transform.scope_uid.clone(),
                script_type: transform.script_type,
                message: transform.message(),
            })
        },
    }
}

#[cfg(test)]
mod tests {
    use crate::utils::task::spawn_tracked_on_tauri_runtime;
    use std::future::Future;
    use tokio_util::task::TaskTracker;
    #[test]
    fn tracked_status_task_can_start_from_synchronous_setup() {
        let tasks = TaskTracker::new();
        let (started, started_rx) = std::sync::mpsc::channel();
        let (release, release_rx) = tokio::sync::oneshot::channel();
        spawn_tracked_on_tauri_runtime(&tasks, async move {
            started.send(()).expect("test receiver is alive");
            let _ = release_rx.await;
        });
        started_rx.recv().expect("tracked task should start");
        assert_eq!(tasks.len(), 1);
        tasks.close();
        let wait_is_pending = tauri::async_runtime::block_on(async {
            let mut wait = Box::pin(tasks.wait());
            std::future::poll_fn(|context| {
                std::task::Poll::Ready(wait.as_mut().poll(context).is_pending())
            })
            .await
        });
        assert!(wait_is_pending, "tracker must wait for its in-flight task");
        release.send(()).expect("tracked task is still waiting");
        tauri::async_runtime::block_on(tasks.wait());
    }
}

#[cfg(test)]
#[test]
fn local_runtime_preserves_the_reconciler_build_service() {
    use chimera_core::client::{runtime::RuntimePaths, runtime_build::RuntimeBuildService};
    use std::sync::Arc;
    let dir = tempfile::tempdir().unwrap();
    let builder = Arc::new(RuntimeBuildService::new(
        Arc::new(
            chimera_profile_io::content_source::FsProfileContentSource::new(dir.path().into()),
        ),
        Arc::new(|_| panic!("no core in fixture")),
        RuntimePaths::from_config_root(dir.path().into()),
        Arc::new(|| Err("fixture".into())),
    ));
    let inputs = host_inputs(builder.clone());
    assert!(Arc::ptr_eq(&inputs.runtime_build, &builder));
}
