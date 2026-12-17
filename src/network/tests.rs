use super::*;

fn adapter(id: u128, name: &str, bytes: [u64; 2]) -> Adapter {
    Adapter {
        id,
        index: id as u32,
        name: name.into(),
        up: true,
        bytes,
    }
}
fn sample(a: Adapter) -> Inventory {
    Inventory {
        routed: Some(a.id),
        adapters: vec![a],
    }
}
fn route(index: u32, cost: u64) -> Route {
    Route {
        index,
        cost,
        v6: false,
        half: 0,
    }
}

#[test]
fn route_selection_uses_one_adapter_including_split_vpn() {
    let mut adapters = vec![
        adapter(1, "Wi-Fi", [10, 20]),
        adapter(2, "Ethernet", [100, 200]),
        adapter(3, "VPN", [110, 220]),
    ];
    let mut routes = vec![route(1, 30), route(2, 10)];
    assert_eq!(routed(&adapters, &routes), Some(2));
    adapters[1].up = false;
    assert_eq!(routed(&adapters, &routes), Some(1));
    routes.push(Route {
        half: 1,
        ..route(3, 50)
    });
    assert_eq!(routed(&adapters, &routes), Some(1));
    routes.push(Route {
        half: 2,
        ..route(3, 50)
    });
    assert_eq!(routed(&adapters, &routes), Some(3));
    assert_eq!(
        routed(
            &adapters,
            &[Route {
                v6: true,
                ..route(1, 10)
            }]
        ),
        Some(1)
    );
    assert_eq!(routed(&adapters, &[]), None);
    let mut s = State::default();
    let now = Instant::now();
    s.observe(
        now,
        Inventory {
            adapters: adapters.clone(),
            routed: Some(3),
        },
        None,
    );
    adapters[0].bytes = [110, 220];
    adapters[2].bytes = [200, 300];
    s.observe(
        now + Duration::from_secs(1),
        Inventory {
            adapters,
            routed: Some(3),
        },
        None,
    );
    assert_eq!(s.rates, Some([90., 80.]));
}

#[test]
fn measured_time_idle_resume_rollback_and_route_change() {
    let base = Instant::now();
    let mut s = State::default();
    let mut read = |ms, id, bytes| {
        s.observe(
            base + Duration::from_millis(ms),
            sample(adapter(id, "A", bytes)),
            None,
        );
        s.rates
    };
    assert_eq!(read(0, 1, [100, 200]), None);
    assert_eq!(read(1500, 1, [250, 500]), Some([100., 200.]));
    assert_eq!(read(2500, 1, [250, 500]), Some([0., 0.]));
    assert_eq!(read(3500, 1, [249, 501]), None);
    assert_eq!(read(4500, 2, [1000, 2000]), None);
    assert_eq!(read(14500, 2, [8000, 9000]), None);
    assert_eq!(read(15500, 2, [8100, 9500]), Some([100., 500.]));
    assert_eq!(read(15500, 2, [8300, 9600]), None);
}

#[test]
fn manual_pin_survives_rename_disconnect_and_index_reuse() {
    let mut s = State::default();
    let now = Instant::now();
    let mut read = |seconds, a: Adapter| {
        s.observe(
            now + Duration::from_secs(seconds),
            Inventory {
                routed: Some(2),
                adapters: vec![a, adapter(2, "Default", [10000, 10000])],
            },
            Some(1),
        );
        s.rates
    };
    assert_eq!(read(0, adapter(1, "A", [10, 20])), None);
    assert_eq!(read(1, adapter(1, "B", [40, 50])), Some([30., 30.]));
    assert_eq!(
        read(
            2,
            Adapter {
                up: false,
                ..adapter(1, "B", [70, 80])
            }
        ),
        None
    );
    assert_eq!(read(3, adapter(1, "B", [100, 120])), None);
    assert_eq!(
        read(
            4,
            Adapter {
                index: 1,
                ..adapter(3, "B", [300, 400])
            }
        ),
        None
    );
    assert_eq!(read(5, adapter(1, "B", [500, 600])), None);
    assert_eq!(read(6, adapter(1, "B", [510, 650])), Some([10., 50.]));
}

#[test]
fn units_are_bounded_decimal_bytes_per_second() {
    for (value, expected) in [
        (0., "0 B/s"),
        (999., "999 B/s"),
        (1000., "1.0 KB/s"),
        (12_345_678., "12 MB/s"),
        (999_999., "1.0 MB/s"),
        (2.5e9, "2.5 GB/s"),
        (3e12, "3.0 TB/s"),
        (1e17, ">999 TB/s"),
    ] {
        assert_eq!(format_rate(value), expected);
    }
}

#[test]
#[ignore = "read-only live Windows adapter and counter verification"]
fn live_counters() {
    let start = Instant::now();
    let mut state = State::default();
    for i in 0..5 {
        std::thread::sleep(Duration::from_secs(i).saturating_sub(start.elapsed()));
        let now = Instant::now();
        let data = inventory(true).expect("Windows interface counters");
        let id = data.routed.expect("requires a connected default route");
        let selected = data.adapters.iter().find(|a| a.id == id).unwrap();
        let mut row = MIB_IF_ROW2 {
            InterfaceIndex: selected.index,
            ..Default::default()
        };
        unsafe {
            GetIfEntry2(&mut row).ok().unwrap();
        }
        assert_eq!(row.InterfaceGuid.to_u128(), id);
        assert!(row.InOctets >= selected.bytes[0] && row.OutOctets >= selected.bytes[1]);
        println!(
            "{} adapters, routed index {}, type {}, bytes {:?}",
            data.adapters.len(),
            selected.index,
            row.Type,
            selected.bytes
        );
        state.observe(now, data, None);
    }
    println!("Final receive and transmit B/s {:?}", state.rates);
    assert!(state.rates.is_some());
}

#[test]
#[ignore = "run the background reader on the current Windows default route"]
fn live_worker() {
    crate::features::network_for_layout();
    let mut monitor = crate::metrics::Monitor::new();
    let receive = |m: &mut crate::metrics::Monitor| {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(7) {
            m.network.tick();
            if m.network.state.rates.is_some() {
                return;
            }
            std::thread::sleep(Duration::from_millis(150));
        }
        panic!("no live adapter rates");
    };
    receive(&mut monitor);
    monitor.resume();
    assert!(monitor.network.inactive());
    receive(&mut monitor);
    monitor.network.reset();
    let start = Instant::now();
    while !monitor.network.thread.as_ref().unwrap().is_finished() {
        assert!(start.elapsed() < Duration::from_secs(3));
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn stable_routes_only_read_the_selected_adapter_and_changes_refresh_immediately() {
    let mut reader = Reader::default();
    let t = Instant::now();
    let snapshots = std::cell::Cell::new(0);
    let mut read = |sec, pin, generation, watch, ok: bool| {
        reader.read(
            t + Duration::from_secs(sec),
            pin,
            generation,
            watch,
            |automatic| {
                assert_eq!(automatic, pin.is_none());
                snapshots.set(snapshots.get() + 1);
                Some(sample(adapter(5, "Wifi", [100, 200])))
            },
            |a| {
                assert_eq!(a.id, 5);
                ok.then_some([110, 220])
            },
        )
    };
    let mut state = State::default();
    for second in 0..15 {
        let v = read(second, None, 1, true, true);
        state.record(v.at, v.inventory, v.pin, v.counters);
        if second == 1 {
            assert_eq!(state.rates, Some([10., 20.]));
        }
    }
    assert_eq!(snapshots.get(), 1);
    for (s, pin, g, watch, ok) in [
        (15, None, 1, true, true),     // safety refresh
        (16, None, 2, true, true),     // route change
        (17, Some(5), 2, true, true),  // manual selection
        (18, Some(5), 2, true, false), // index reused or interface down
        (19, Some(5), 2, false, true), // notification registration unavailable
    ] {
        assert!(read(s, pin, g, watch, ok).counters.is_none());
    }
    assert_eq!(snapshots.get(), 6);
}

#[test]
fn offline_readers_back_off_without_replaying_old_traffic() {
    let t = Instant::now();
    let mut reader = Reader::default();
    let mut polls = 0;
    for second in 0..=4 {
        let sample = reader.read(
            t + Duration::from_secs(second),
            None,
            0,
            true,
            |_| {
                polls += 1;
                None
            },
            |_| panic!("an offline adapter was polled"),
        );
        assert!(sample.counters.is_none());
        assert!(sample.inventory.adapters.is_empty());
    }
    assert_eq!(polls, 2);
}
