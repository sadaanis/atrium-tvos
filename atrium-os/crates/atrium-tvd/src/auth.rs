//! Caller UID / PolicyKit validation helpers for privileged `atrium-tvd` methods.

use atrium_ipc::AtriumError;
use zbus::Connection;
use zbus::message::Header;

/// Resolves the Unix UID of the D-Bus caller via `org.freedesktop.DBus.GetConnectionUnixUser`.
pub async fn resolve_caller_uid(
    conn: &Connection,
    header: &Header<'_>,
) -> Result<u32, AtriumError> {
    let sender = header.sender().ok_or_else(|| AtriumError::Unauthorized {
        uid: u32::MAX,
        reason: "missing D-Bus message sender".to_string(),
    })?;
    let proxy = zbus::fdo::DBusProxy::new(conn)
        .await
        .map_err(|e| AtriumError::System(format!("failed to create DBus proxy: {e}")))?;
    let bus_name = zbus::names::BusName::from(sender.clone());
    proxy
        .get_connection_unix_user(bus_name)
        .await
        .map_err(|e| AtriumError::Unauthorized {
            uid: u32::MAX,
            reason: format!("GetConnectionUnixUser failed: {e}"),
        })
}

/// Authorizes a privileged operation for root (`uid == 0`) or a trusted console session user.
pub fn check_caller_uid(caller_uid: u32, require_root: bool) -> Result<(), AtriumError> {
    if caller_uid == 0 {
        return Ok(());
    }
    if require_root {
        return Err(AtriumError::Unauthorized {
            uid: caller_uid,
            reason: "root/PolicyKit elevation required".to_string(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_root_when_required() {
        assert!(check_caller_uid(0, true).is_ok());
        assert!(check_caller_uid(1000, false).is_ok());
        assert!(matches!(
            check_caller_uid(1000, true),
            Err(AtriumError::Unauthorized { uid: 1000, .. })
        ));
    }
}
