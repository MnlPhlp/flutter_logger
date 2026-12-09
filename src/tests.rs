use std::{
    process::Command,
    sync::{mpsc, Arc, Mutex, PoisonError},
    thread,
    time::Duration,
};

use log::{info, warn};

use crate::{logger::LogSink, LogEntry};

static TEST_LOCK: Mutex<()> = Mutex::new(());

#[derive(Default, Clone)]
struct TestLogSink {
    calls: Arc<Mutex<i32>>,
    last_arg: Arc<Mutex<Option<LogEntry>>>,
}

impl LogSink for TestLogSink {
    fn send(&self, entry: LogEntry) {
        *self.last_arg.lock().unwrap() = Some(entry);
        *self.calls.lock().unwrap() += 1;
    }
}

struct LoggingOnDropSink;

impl LogSink for LoggingOnDropSink {
    fn send(&self, _entry: LogEntry) {}
}

impl Drop for LoggingOnDropSink {
    fn drop(&mut self) {
        warn!("old sink dropped");
    }
}

#[test]
fn test_log_crate_macros() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let sink = TestLogSink::default();
    crate::init(sink.clone(), log::LevelFilter::Trace).unwrap();

    info!("info log");

    assert!(*sink.calls.lock().unwrap() == 1);
    let msg = sink.last_arg.lock().unwrap().as_ref().unwrap().clone();
    assert!(msg.msg == "info log");
    assert!(msg.lbl == "tests");
}

#[test]
fn test_reinit_drop_logs_without_deadlock() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    crate::init(LoggingOnDropSink, log::LevelFilter::Trace).unwrap();

    let new_sink = TestLogSink::default();
    let new_sink_for_thread = new_sink.clone();
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        crate::init(new_sink_for_thread, log::LevelFilter::Trace).unwrap();
        let _ = tx.send(());
    });

    rx.recv_timeout(Duration::from_secs(2))
        .expect("reinitializing logger deadlocked while dropping previous sink");

    assert_eq!(*new_sink.calls.lock().unwrap(), 1);
    let msg = new_sink.last_arg.lock().unwrap().as_ref().unwrap().clone();
    assert_eq!(msg.msg, "old sink dropped");
}

#[test]
fn test_example() {
    let output = Command::new("./run.sh").current_dir("./example").output();
    println!("{output:?}");
    assert!(output.is_ok());
    let output = output.unwrap();
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout);
    assert!(text.is_ok());
    let text = text.unwrap();
    assert!(text.contains("test called Log info!() with: 12"));
    assert!(text.contains("this should be passed to dart"));
}
