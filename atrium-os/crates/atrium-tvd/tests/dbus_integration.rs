//! Live end-to-end D-Bus integration test against the real `atrium-tvd --session` binary.

use std::process::{Child, Command, Stdio};
use std::time::Duration;

use atrium_ipc::dbus::{
    BUS_TVD, IFACE_ACHIEVEMENTS, IFACE_COMPAT, IFACE_DOWNLOADS, IFACE_EMULATORS,
    IFACE_GAME_LAUNCHER, IFACE_HARDWARE, IFACE_MEDIA, IFACE_SYSTEM, IFACE_USER_MANAGER,
    PATH_ACHIEVEMENTS, PATH_COMPAT, PATH_DOWNLOADS, PATH_EMULATORS, PATH_GAME_LAUNCHER,
    PATH_HARDWARE, PATH_MEDIA, PATH_SYSTEM, PATH_USER_MANAGER,
};

struct Guard(Child);

impl Drop for Guard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[tokio::test]
async fn atrium_tvd_serves_all_interfaces_on_session_bus() {
    if std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_none() {
        return;
    }

    let bin = env!("CARGO_BIN_EXE_atrium-tvd");
    let child = Command::new(bin)
        .arg("--session")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    let Ok(child) = child else { return };
    let _guard = Guard(child);

    let Ok(conn) = zbus::Connection::session().await else {
        return;
    };

    // Wait briefly for `org.atrium.Tvd` name ownership.
    let mut ready = false;
    for _ in 0..25 {
        if conn
            .call_method(
                Some(BUS_TVD),
                PATH_SYSTEM,
                Some(IFACE_SYSTEM),
                "Version",
                &(),
            )
            .await
            .is_ok()
        {
            ready = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(80)).await;
    }
    assert!(
        ready,
        "atrium-tvd did not claim org.atrium.Tvd on session bus"
    );

    let version_msg = conn
        .call_method(
            Some(BUS_TVD),
            PATH_SYSTEM,
            Some(IFACE_SYSTEM),
            "Version",
            &(),
        )
        .await;
    assert!(version_msg.is_ok());

    let gpu_msg = conn
        .call_method(
            Some(BUS_TVD),
            PATH_HARDWARE,
            Some(IFACE_HARDWARE),
            "ProbeGpuJson",
            &(),
        )
        .await;
    assert!(gpu_msg.is_ok());
    if let Ok(reply) = gpu_msg {
        let body: Result<String, _> = reply.body().deserialize();
        assert!(body.is_ok_and(|s| s.contains("vendor")));
    }

    // Steam must NEVER be allowed as an OS login provider.
    let steam_reject = conn
        .call_method(
            Some(BUS_TVD),
            PATH_USER_MANAGER,
            Some(IFACE_USER_MANAGER),
            "ValidateProfileRequest",
            &("alice", "steam"),
        )
        .await;
    assert!(steam_reject.is_err());

    // Steam Big Picture must avoid `-steamos3` unless session select is mapped.
    let steam_args = conn
        .call_method(
            Some(BUS_TVD),
            PATH_GAME_LAUNCHER,
            Some(IFACE_GAME_LAUNCHER),
            "SteamBigPictureArgs",
            &(false,),
        )
        .await;
    assert!(steam_args.is_ok());
    if let Ok(reply) = steam_args {
        let args: Result<Vec<String>, _> = reply.body().deserialize();
        assert!(args.is_ok_and(
            |v| v.contains(&"-gamepadui".to_string()) && !v.contains(&"-steamos3".to_string())
        ));
    }

    let preflight = conn
        .call_method(
            Some(BUS_TVD),
            PATH_SYSTEM,
            Some(IFACE_SYSTEM),
            "WindowsModePreflightJson",
            &(),
        )
        .await;
    assert!(preflight.is_ok());

    let dls = conn
        .call_method(
            Some(BUS_TVD),
            PATH_DOWNLOADS,
            Some(IFACE_DOWNLOADS),
            "ListDownloadsJson",
            &(),
        )
        .await;
    assert!(dls.is_ok());

    let debrid = conn
        .call_method(
            Some(BUS_TVD),
            PATH_DOWNLOADS,
            Some(IFACE_DOWNLOADS),
            "GetDebridConfigJson",
            &(),
        )
        .await;
    assert!(debrid.is_ok());
    if let Ok(reply) = debrid {
        let body: Result<String, _> = reply.body().deserialize();
        assert!(body.is_ok_and(|s| s.contains("torbox") && s.contains("real_debrid")));
    }

    let policy = conn
        .call_method(
            Some(BUS_TVD),
            PATH_DOWNLOADS,
            Some(IFACE_DOWNLOADS),
            "SetSeedingPolicy",
            &(true, 0.0_f64),
        )
        .await;
    assert!(policy.is_ok());

    for method in [
        "ProbeCompatToolsJson",
        "GetEpicStatusJson",
        "ListInstalledProtonsJson",
        "ListScanRootsJson",
        "ListCompatJobsJson",
    ] {
        let reply = conn
            .call_method(Some(BUS_TVD), PATH_COMPAT, Some(IFACE_COMPAT), method, &())
            .await;
        assert!(reply.is_ok(), "Compat method {method} failed");
    }

    for method in [
        "ListEmulatorsJson",
        "GetRomRoot",
        "ListRomsJson",
        "ListPs2MemcardsJson",
        "ListRecompsJson",
        "ListEmulatorJobsJson",
    ] {
        let reply = conn
            .call_method(
                Some(BUS_TVD),
                PATH_EMULATORS,
                Some(IFACE_EMULATORS),
                method,
                &(),
            )
            .await;
        assert!(reply.is_ok(), "Emulators method {method} failed");
    }

    for method in ["ListSummariesJson", "GetRetroConfigJson"] {
        let reply = conn
            .call_method(
                Some(BUS_TVD),
                PATH_ACHIEVEMENTS,
                Some(IFACE_ACHIEVEMENTS),
                method,
                &(),
            )
            .await;
        assert!(reply.is_ok(), "Achievements method {method} failed");
    }
    let souv = conn
        .call_method(
            Some(BUS_TVD),
            PATH_ACHIEVEMENTS,
            Some(IFACE_ACHIEVEMENTS),
            "ListSouvenirsJson",
            &("",),
        )
        .await;
    assert!(souv.is_ok(), "ListSouvenirsJson failed");
    let scx = conn
        .call_method(
            Some(BUS_TVD),
            PATH_SYSTEM,
            Some(IFACE_SYSTEM),
            "GetScxStatusJson",
            &(),
        )
        .await;
    assert!(scx.is_ok(), "GetScxStatusJson failed");
    let ipb = conn
        .call_method(
            Some(BUS_TVD),
            PATH_HARDWARE,
            Some(IFACE_HARDWARE),
            "GetInputplumberBindingsJson",
            &("Tactical Shooter",),
        )
        .await;
    assert!(ipb.is_ok(), "GetInputplumberBindingsJson failed");
    let ha = conn
        .call_method(
            Some(BUS_TVD),
            PATH_MEDIA,
            Some(IFACE_MEDIA),
            "GetHolyarrsStatusJson",
            &(),
        )
        .await;
    assert!(ha.is_ok(), "GetHolyarrsStatusJson failed");
    if let Ok(reply) = ha {
        let body: Result<String, _> = reply.body().deserialize();
        assert!(body.is_ok_and(|s| s.contains("moonfin_fused") && s.contains("6262")));
    }
}
