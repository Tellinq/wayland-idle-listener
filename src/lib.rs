use std::sync::{Arc, Mutex};
use std::thread;
use wayland_client::{
    protocol::{wl_registry, wl_seat},
    Connection, Dispatch, EventQueue, Proxy,
};
use wayland_protocols::ext::idle_notify::v1::client::{
    ext_idle_notification_v1::{self, ExtIdleNotificationV1},
    ext_idle_notifier_v1::{self, ExtIdleNotifierV1},
};

struct State {
    seat: Option<wl_seat::WlSeat>,
    notifier: Option<ExtIdleNotifierV1>,
    notification: Option<ExtIdleNotificationV1>,
    timeout_ms: u32,
    callback: Arc<Mutex<dyn FnMut(bool) + Send>>,
}

impl State {
    fn new(timeout_ms: u32, callback: Arc<Mutex<dyn FnMut(bool) + Send>>) -> Self {
        Self {
            seat: None,
            notifier: None,
            notification: None,
            timeout_ms,
            callback,
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for State {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &wayland_client::QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global { name, interface, version } = event {
            if interface == wl_seat::WlSeat::interface().name {
                state.seat = Some(registry.bind(name, version.min(7), qh, ()));
            }
            if interface == ext_idle_notifier_v1::ExtIdleNotifierV1::interface().name {
                state.notifier = Some(registry.bind(name, version.min(1), qh, ()));
            }
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for State {
    fn event(
        _: &mut Self,
        _: &wl_seat::WlSeat,
        _: wl_seat::Event,
        _: &(),
        _: &Connection,
        _: &wayland_client::QueueHandle<Self>,
    ) {
        // No seat events needed
    }
}

impl Dispatch<ExtIdleNotifierV1, ()> for State {
    fn event(
        state: &mut Self,
        notifier: &ExtIdleNotifierV1,
        _: ext_idle_notifier_v1::Event,
        _: &(),
        _: &Connection,
        qh: &wayland_client::QueueHandle<Self>,
    ) {
        if state.notification.is_none() {
            if let Some(seat) = &state.seat {
                state.notification = Some(notifier.get_idle_notification(state.timeout_ms, seat, qh, ()));
            }
        }
    }
}

impl Dispatch<ExtIdleNotificationV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ExtIdleNotificationV1,
        event: ext_idle_notification_v1::Event,
        _: &(),
        _: &Connection,
        _: &wayland_client::QueueHandle<Self>,
    ) {
        let is_idled = matches!(event, ext_idle_notification_v1::Event::Idled);
        let mut cb = state.callback.lock().unwrap();
        cb(is_idled);
    }
}

/// Start the idle listener in a background thread.
/// Calls the callback with true on idle, false on resume.
pub fn start_idle_listener(timeout_sec: u32, callback: impl FnMut(bool) + Send + 'static) {
    let timeout_ms = timeout_sec * 1000;
    let callback = Arc::new(Mutex::new(callback));

    thread::spawn(move || {
        let conn = Connection::connect_to_env().expect("Failed to connect to Wayland");
        let mut event_queue: EventQueue<State> = conn.new_event_queue();
        let qh = event_queue.handle();

        let mut state = State::new(timeout_ms, callback.clone());

        conn.display().get_registry(&qh, ());

        event_queue.roundtrip(&mut state).unwrap();

        if let (Some(notifier), Some(seat)) = (&state.notifier, &state.seat) {
            state.notification = Some(notifier.get_idle_notification(timeout_ms, seat, &qh, ()));
        }

        loop {
            event_queue.blocking_dispatch(&mut state).unwrap();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_listener_creation() {
        // Basic smoke test; actual events require Wayland env
        let _handle = start_idle_listener(5, |_| {});
        // Let it run briefly
        thread::sleep(std::time::Duration::from_secs(1));
    }
}