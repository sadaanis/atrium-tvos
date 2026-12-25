//! SSDP `M-SEARCH` builder and response parser for zero-config LAN TV discovery.

use crate::backend::{DiscoveredTv, TvProtocol};

/// Builds a standard SSDP multicast `M-SEARCH` UDP payload.
#[must_use]
pub fn build_ssdp_msearch(search_target: &str) -> String {
    format!(
        "M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\nMAN: \"ssdp:discover\"\r\nMX: 2\r\nST: {search_target}\r\n\r\n"
    )
}

/// Classifies an SSDP response datagram into a `DiscoveredTv` if it matches a supported TV.
#[must_use]
pub fn parse_ssdp_response(response: &str) -> Option<DiscoveredTv> {
    let mut st = String::new();
    let mut location = String::new();
    let mut server = String::new();

    for line in response.lines() {
        let Some((k, v)) = line.split_once(':') else {
            continue;
        };
        let key = k.trim().to_ascii_lowercase();
        let val = v.trim();
        match key.as_str() {
            "st" | "usn" if st.is_empty() => st = val.to_ascii_lowercase(),
            "location" => location = val.to_string(),
            "server" => server = val.to_string(),
            _ => {}
        }
    }

    let (protocol, default_port, default_name) = if st.contains("samsung") {
        (TvProtocol::SamsungTizen, 8002, "Samsung Tizen TV")
    } else if st.contains("webos") || st.contains("lge") {
        (TvProtocol::LgWebOs, 3001, "LG webOS TV")
    } else if st.contains("roku:ecp") {
        (TvProtocol::RokuEcp, 8060, "Roku TV")
    } else if st.contains("scalarwebapi") || st.contains("bravia") || st.contains("sony") {
        (TvProtocol::AndroidTvBravia, 80, "Sony Bravia / Android TV")
    } else {
        return None;
    };

    let host = extract_host(&location)?;
    Some(DiscoveredTv {
        name: if server.is_empty() {
            default_name.to_string()
        } else {
            format!("{default_name} ({server})")
        },
        protocol,
        host,
        port: default_port,
        mac_address: None,
    })
}

fn extract_host(location_url: &str) -> Option<String> {
    let without_scheme = location_url
        .strip_prefix("http://")
        .or_else(|| location_url.strip_prefix("https://"))?;
    let authority = without_scheme.split('/').next()?;
    let host = authority.split(':').next()?;
    (!host.is_empty()).then(|| host.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_ssdp_responses_for_all_four_lan_protocols() {
        let cases = [
            (
                "HTTP/1.1 200 OK\r\nST: urn:samsung.com:device:RemoteControlReceiver:1\r\nLOCATION: http://192.168.1.20:8001/api/v2/\r\n",
                TvProtocol::SamsungTizen,
                "192.168.1.20",
            ),
            (
                "HTTP/1.1 200 OK\r\nST: urn:lge-com:service:webos-second-screen:1\r\nLOCATION: http://192.168.1.21:3000/\r\n",
                TvProtocol::LgWebOs,
                "192.168.1.21",
            ),
            (
                "HTTP/1.1 200 OK\r\nST: roku:ecp\r\nLOCATION: http://192.168.1.22:8060/\r\n",
                TvProtocol::RokuEcp,
                "192.168.1.22",
            ),
            (
                "HTTP/1.1 200 OK\r\nST: urn:schemas-sony-com:service:ScalarWebAPI:1\r\nLOCATION: http://192.168.1.23:80/sony/\r\n",
                TvProtocol::AndroidTvBravia,
                "192.168.1.23",
            ),
        ];

        for (raw, expected_proto, expected_host) in cases {
            let parsed = parse_ssdp_response(raw);
            assert!(parsed.is_some());
            if let Some(tv) = parsed {
                assert_eq!(tv.protocol, expected_proto);
                assert_eq!(tv.host, expected_host);
            }
        }
        assert!(build_ssdp_msearch("ssdp:all").contains("239.255.255.250:1900"));
    }
}
