use std::env;

use wayland_client::{
    protocol::{wl_registry, wl_seat},
    Connection, Dispatch, EventQueue, QueueHandle, Proxy,
};
use wayland_protocols::ext::idle_notify::v1::client::{
    ext_idle_notification_v1, ext_idle_notifier_v1,
};

struct State {
    seat: Option<wl_seat::WlSeat>,
    notifier: Option<ext_idle_notifier_v1::ExtIdleNotifierV1>,
    notification: Option<ext_idle_notification_v1::ExtIdleNotificationV1>,
    timeout_ms: u32,
}

impl State {
    fn new(timeout_ms: u32) -> Self {
        Self {
            seat: None,
            notifier: None,
            notification: None,
            timeout_ms,
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for State {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _conn: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        match event {
            wl_registry::Event::Global { name, interface, version } => {
                if interface == wl_seat::WlSeat::interface().name {
                    let seat = registry.bind::<wl_seat::WlSeat, _, _>(
                        name,
                        version.min(7),
                        qh,
                        (),
                    );
                    state.seat = Some(seat);
                }

                if interface == ext_idle_notifier_v1::ExtIdleNotifierV1::interface().name {
                    let notifier = registry.bind::<ext_idle_notifier_v1::ExtIdleNotifierV1, _, _>(
                        name,
                        version.min(1),
                        qh,
                        (),
                    );
                    state.notifier = Some(notifier);
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for State {
    fn event(
        _state: &mut Self,
        _seat: &wl_seat::WlSeat,
        _event: wl_seat::Event,
        _: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        // seat events not needed
    }
}

impl Dispatch<ext_idle_notifier_v1::ExtIdleNotifierV1, ()> for State {
    fn event(
        state: &mut Self,
        notifier: &ext_idle_notifier_v1::ExtIdleNotifierV1,
        _event: ext_idle_notifier_v1::Event,
        _: &(),
        _conn: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if state.notification.is_none() {
            if let Some(seat) = &state.seat {
                let notif: ext_idle_notification_v1::ExtIdleNotificationV1 =
                    notifier.get_idle_notification(state.timeout_ms, seat, qh, ());
                state.notification = Some(notif);
            }
        }
    }
}

impl Dispatch<ext_idle_notification_v1::ExtIdleNotificationV1, ()> for State {
    fn event(
        _state: &mut Self,
        _obj: &ext_idle_notification_v1::ExtIdleNotificationV1,
        event: ext_idle_notification_v1::Event,
        _: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        match event {
            ext_idle_notification_v1::Event::Idled => println!("IDLED"),
            ext_idle_notification_v1::Event::Resumed => println!("RESUMED"),
            _ => {}
        }
    }
}

fn main() {
    let timeout_sec: u32 = env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(300);

    let timeout_ms = timeout_sec * 1000;

    let conn = Connection::connect_to_env().expect("Failed to connect to Wayland");
    let display = conn.display();

    let mut event_queue: EventQueue<State> = conn.new_event_queue();
    let qh = event_queue.handle();

    let mut state = State::new(timeout_ms);

    display.get_registry(&qh, ());

    event_queue.roundtrip(&mut state).unwrap();

    if let (Some(notifier), Some(seat)) = (&state.notifier, &state.seat) {
        let notif: ext_idle_notification_v1::ExtIdleNotificationV1 =
            notifier.get_idle_notification(timeout_ms, &seat, &qh, ());
        state.notification = Some(notif);
    }

    loop {
        event_queue.blocking_dispatch(&mut state).unwrap();
    }
}
