use std::io;
use std::process::{Command, Output};
use std::time::Duration;

pub(crate) async fn output_with_timeout(
    command: Command,
    duration: Duration,
) -> io::Result<Output> {
    let mut command = tokio::process::Command::from(command);
    command.kill_on_drop(true);
    tokio::time::timeout(duration, command.output())
        .await
        .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "Subprocess timed out"))?
}

#[cfg(all(test, unix))]
#[tokio::test]
async fn subprocess_timeout_terminates_a_stalled_child() {
    let mut command = Command::new("sh");
    command.args(["-c", "exec sleep 30"]);
    let error = output_with_timeout(command, Duration::from_millis(100))
        .await
        .unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::TimedOut);
}
