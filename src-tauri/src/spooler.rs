pub fn start_monitor_thread(state: Arc<Mutex<EngineState>>, app: AppHandle) {
    std::thread::spawn(move || {
        let (mut watcher, init_msg) = PrintEventWatcher::new();
        {
            let mut st = state.lock().unwrap();
            let spool_str = st.spool_dir.display().to_string();
            st.push_log(
                Some(&app),
                format!("COOL PRINT aktif (Mode Per Lembar • Spool: {})", spool_str),
            );
            if let Some(msg) = init_msg {
                st.push_log(Some(&app), msg);
            }
        }

        loop {
            let snapshot = {
                let mut st = state.lock().unwrap();
                st.poll_tick(&app, &mut watcher);
                st.snapshot()
            };
            let _ = app.emit("state-update", snapshot);
            std::thread::sleep(Duration::from_millis(250));
        }
    });
}
