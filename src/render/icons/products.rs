//! Original role drawings for products whose saved suffix is too general.
//! The pack frame, colours and attachment points are shared with all icons.
use super::*;

// Both NSX tiers forward traffic. Leave the centre of the same four-arrow
// router free for the tier number, even in a monochrome export.
const ROUTER: &str = "M16 0.5a15.5 15.5 0 1 1 0 31a15.5 15.5 0 1 1 0-31Z";
const ROUTING: &str = "M16 4L20.5 8H18V10H14V8H11.5Z M16 28L11.5 24H14V22H18V24H20.5Z
                       M4 14.5H7V12L11 16 7 20V17.5H4Z M28 14.5H25V12L21 16 25 20V17.5H28Z";

// A scope contains resources. No person silhouette for a project, account
// or subscription. The caption and the plate identify the provider.
const SCOPE: &str = "M1 3H9V6H4V27H28V6H23V3H31V30H1Z";

pub(super) fn artwork(key: &str) -> Option<&'static [Layer]> {
    Some(match key {
        "vmware:router" => layers![
            Ink => ROUTER,
            Paper => ROUTING,
            Paper => "M11.5 14Q11.5 10.5 16 10.5T20.5 14V18Q20.5 21.5 16 21.5T11.5 18Z",
            Ink => "M14.5 14Q14.5 13 16 13T17.5 14V18Q17.5 19 16 19T14.5 18Z",
        ],
        "vmware:route" => layers![
            Ink => ROUTER,
            Paper => "M16 3a13 13 0 1 1 0 26a13 13 0 1 1 0-26Z",
            Ink => ROUTING,
            Ink => "M12 13L15.5 10.5H18V19H20V21.5H12V19H14.5V14.5L12 16Z",
        ],
        // Route advertisements, not a forwarding hop or a routing table.
        "gcp:route" => layers![
            Ink => "M5 4H21V1L28 6 21 10V7.5H5Z M27 24.5H11V22L4 26 11 31V28H27Z",
            Ink => "M2 11H7Q12 11 10 16Q12 21 7 21H2Z
                    M21 11V13.5H15V18.5H18.5V17H17V15H21V21H12V11Z
                    M23 11H30V18H26V21H23Z",
            Paper => "M5 13H7.5V15H5Z M5 17H7.5V19H5Z M26 13H28V15.5H26Z",
        ],
        "aws:account" | "azure:account" | "gcp:account" => layers![
            Ink => SCOPE,
            Ink => "M11 1H21V10H11Z M14.5 10H17.5V12H23.5V17H20.5V15H11.5V17H8.5V12H14.5Z
                    M6 17H14V24H6Z M18 17H26V24H18Z",
        ],
        "azure:storage" => layers![
            Ink => SCOPE,
            Ink => "M5.5 11C5.5 7 15 7 15 11L14 23H7Z M17 10H21L23 13H26.5V23H17Z",
            Paper => "M8 11H12.5V13.5H8Z M19 15H25V17H19Z",
        ],
        // The proxy services support L4 and L7. OCI's pass-through network
        // load balancer works at L3 and L4. Keep the same fan-out below.
        "azure:l7" | "oci:l7" => layers![
            Ink => "M0 2.5L2.5 0H29.5L32 2.5V14H0Z",
            Paper => "M1.5 2H4V9.5H7V12H1.5Z M9.5 2H12L10.5 7H12.5V4H15V7H16V9.5H15V12H12.5V9.5H8V7Z
                      M20 1.5H22.5L19 12.5H16.5Z M23 2H30.5V4.5L27 12H24L27.5 4.5H23Z",
            Ink => roles::BALANCE,
            Mid => roles::BACKENDS,
        ],
        "oci:l4" => layers![
            Ink => "M0 1H3V10H6.5V13H0Z M8 1H15V13H8V10H12.5V8.5H9V5.5H12.5V4H8Z
                    M20 0H23L19 13H16Z M25 1H28L26 7H28V3H31V7H32V10H31V13H28V10H23V7Z",
            Ink => roles::BALANCE,
            Mid => roles::BACKENDS,
        ],
        // DNS answers steer clients, while the accelerator carries traffic.
        "azure:global" => layers![
            Ink => "M1 3H7Q10 3 10 6V12Q10 15 7 15H1Z
                    M11.5 3H14.5L18 9V3H21V15H18L14.5 9V15H11.5Z
                    M31 3V6H26.5Q25 6.5 27 7.5C33 8.5 32.5 15 27 15H22.5V12H27Q29 11.5 26.5 10.5C21 9.5 21.5 3 26.5 3Z",
            Paper => "M4 6H7V12H4Z",
            Ink => "M14 17H18V19H25V23H22V22H10V23H7V19H14Z M2 25H13V31H2Z M19 25H30V31H19Z",
        ],
        "aws:global" => layers![
            Ink => "M10 6a10 10 0 1 1 0 20a10 10 0 1 1 0-20Z",
            Paper => "M3 14.5Q4 10 7 9L5.5 14.5Z M8 14.5Q10 3 12 14.5Z M14.5 14.5L13 9Q16 10 17 14.5Z
                      M3 17.5H5.5L7 23Q4 22 3 17.5Z M8 17.5H12Q10 29 8 17.5Z M14.5 17.5H17Q16 22 13 23Z",
            Ink => "M17 10L23 4 20 1H31V12L26 7 20 13Z M17 22L20 19 26 25 31 20V31H20L23 28Z",
        ],
        // Devices below the console are the managed endpoints.
        "ms:mobile" => layers![
            Ink => "M3 1H29V17H18V20H14V17H3Z M1 20H20V29H1Z M0 30H21V32H0Z M23 18H32V32H23Z",
            Paper => "M8 9L11 6 14 9 21 3 24 6 14 15Z M4 23H17V26H4Z M25.5 21H29.5V27H25.5Z",
            Light => "M26 28.5H29V30H26Z",
        ],
        "azure:iot" => layers![
            Ink => "M2 6Q16 -6 30 6L27.5 9Q16 -1 4.5 9Z M7 11Q16 3 25 11L22.5 14Q16 8 9.5 14Z",
            Ink => "M16 13a5 5 0 1 1 0 10a5 5 0 1 1 0-10Z M1 24H8V31H1Z M12.5 25H19.5V32H12.5Z M24 24H31V31H24Z",
            Ink => "M5 24L11.5 18 14 20.5 8 26Z M14.5 22H17.5V26H14.5Z M18 20.5L20.5 18 27 24 24 26Z",
        ],
        "cisco:sdwan" => layers![
            Ink => "M3 2H29V18H18V20H28V24H24V23H18V24H14V23H8V24H4V20H14V18H3Z
                    M1 25H10V30H1Z M12 25H20V30H12Z M22 25H31V30H22Z",
            Paper => "M6 6H10V4H14V6H26V8.5H14V10H10V8.5H6Z M6 12H18V10H22V12H26V14.5H22V16H18V14.5H6Z",
        ],
        "cisco:vpn" => layers![
            Ink => "M3 4H26V10H22V8H7V21H15V24H3Z M2 26H15V30H0Z
                    M17 17H19V15A5.5 5.5 0 0 1 30 15V17H32V30H17Z",
            Paper => "M22 17H27V15A2.5 2.5 0 0 0 22 15Z M23 21H26V26H23Z",
        ],
        "ms:object" => layers![
            Ink => "M1 5H13L17 9H29Q31 9 31 11V26Q31 28 29 28H3Q1 28 1 26Z",
            Paper => "M6 17Q10 9 20 12L23 9.5V17H15L17.5 14.5Q13 13 9 19Z
                      M26 20Q22 28 12 25L9 27.5V20H17L14.5 22.5Q19 24 23 18Z",
        ],
        // Storage Gateway bridges a local disk and a remote cloud.
        "aws:array" => layers![
            Ink => "M9 12C4 12 4 5 9 5C11 -1 20 -1 22 5C29 5 29 12 24 12Z
                    M1 20C1 16 12 16 12 20V29C12 32 1 32 1 29Z
                    M15 30V22A8 8 0 0 1 31 22V30H28V22A5 5 0 0 0 18 22V30Z",
            Paper => "M3 20Q6 21.5 10 20V22.5Q6 24 3 22.5Z",
            Ink => "M19.5 24H22V21L27 25.5 22 30V27H19.5Z",
        ],
        "oci:endpoint" => layers![
            Ink => "M6 30V13C6 -2 26 -2 26 13V30H22V13C22 3 10 3 10 13V30Z",
            Paper => "M5 12H11V21H5Z M21 8H27V25H21Z",
            Ink => "M1 14.5H19V10L31 16.5 19 23V18.5H1Z",
        ],
        // Storage VM: virtual enclosure around a storage cylinder, not a host.
        "netapp:server" => layers![
            Mid => "M1 1H26V4H4V24H1Z",
            Ink => "M6 11C6 5 31 5 31 11V26C31 32 6 32 6 26Z",
            Paper => "M9 10C9 8 28 8 28 10C28 13 9 13 9 10Z
                      M14 15V17.5H11Q9 17.5 11 18.5L12 19C16 20 15 25 12 25H8V22.5H11Q13 22.5 11 21.5L10 21C6 20 7 15 10 15Z
                      M14.5 15H17L18.5 21 20 15H22.5L20 25H17Z
                      M23 15H25L26.5 18 28 15H30V25H28V20L26.5 23 25 20V25H23Z",
        ],
        // Local tier: disks in one set. FabricPool: data moves between tiers.
        "netapp:storage" => layers![
            Ink => "M1 3H10V6H4V26H10V29H1Z M22 3H31V29H22V26H28V6H22Z",
            Ink => "M6 10C6 6 15 6 15 10V21C15 25 6 25 6 21Z M17 10C17 6 26 6 26 10V21C26 25 17 25 17 21Z",
            Paper => "M8 10H13V12H8Z M19 10H24V12H19Z M6 15Q10.5 17 15 15V18Q10.5 20 6 18Z M17 15Q21.5 17 26 15V18Q21.5 20 17 18Z",
        ],
        "netapp:object" => layers![
            Ink => "M6 12C0 12 0 5 5 5C7 -1 16 -1 18 5C24 5 24 12 19 12Z
                    M2 21C2 16 21 16 21 21V28C21 32 2 32 2 28Z
                    M23 10L27 4 32 10H29V21H32L27 27 23 21H25.5V10Z",
            Paper => "M5 21Q11 23 18 21V24Q11 26 5 24Z",
        ],
        // One physical jack versus a logical interface independent of the jack.
        "netapp:nic" => layers![
            Ink => "M1 4H31V28H1Z",
            Paper => "M5 8H27V21H21V25H11V21H5Z",
            Ink => "M8 8H11V15H8Z M14.5 8H17.5V15H14.5Z M21 8H24V15H21Z",
        ],
        "netapp:vnic" => layers![
            Ink => "M3 3H6V12H11V15H3Z M13 3H16V15H13Z M19 3H29V6H22V8H27V11H22V15H19Z
                    M4 18H28V27H22V31H10V27H4Z",
            Paper => "M8 18H11V23H8Z M14.5 18H17.5V23H14.5Z M21 18H24V23H21Z",
        ],
        // vDS spans two hosts. A port group groups ports on a switch.
        "vmware:fabric" => layers![
            Ink => "M1 2H31V19H18V21H26V25H23V24H9V25H6V21H14V19H1Z
                    M1 25H14V31H1Z M18 25H31V31H18Z",
            Paper => "M3 6H6.5L9 13 11.5 6H15L11 17H7Z
                      M16 5.5H23V3L29 7 23 11V8.5H16Z M28 12.5H21V10L15 14 21 18V15.5H28Z
                      M3 27H6V29H3Z M20 27H23V29H20Z",
        ],
        "vmware:subnet" => layers![
            Ink => "M5 1H15V10H9V14H5Z M17 1H28V4H20V11H25V9H23V6H28V14H17Z
                    M1 16H31V30H1Z",
            Paper => "M9 4H12V7H9Z M4 19H10V25H8.5V27H5.5V25H4Z M13 19H19V25H17.5V27H14.5V25H13Z M22 19H28V25H26.5V27H23.5V25H22Z",
        ],
        "vmware:nic" => layers![
            Ink => "M1 2H4L6 10 8 2H11L7.5 14H4.5Z M12 2H14.5L17 6 19.5 2H22V14H19V8L17 11 15 8V14H12Z
                    M23.5 2H26.5V6L29 2H32L28 8 32 14H28.5L26.5 10V14H23.5Z",
            Ink => "M3 17H29V27H22V31H10V27H3Z",
            Paper => "M8 17H11V23H8Z M14.5 17H17.5V23H14.5Z M21 17H24V23H21Z",
        ],
        // A data-centre switch can serve different layers of the fabric.
        "cisco:leaf" => layers![
            Ink => "M2 5H30V27H2Z",
            Mid => "M0 8H2V24H0Z M30 8H32V24H30Z",
            Paper => roles::switch_face!("9.5"),
        ],
        "cisco:edge" => layers![
            Ink => "M1 8H31V24H1Z",
            Paper => "M3 18H7V21H3Z M10 18H14V21H10Z M14 5H31V22L23 31 14 22Z",
            Ink => "M23 1Q26 4 31 5V14Q31 23 23 28Q15 23 15 14V5Q20 4 23 1Z",
            Paper => "M17 14L19.5 11.5 22 14 27 9 29.5 11.5 22 19Z",
        ],
        "vmware:edge" => layers![
            Mid => "M14 0H18V5H14Z M14 27H18V32H14Z",
            Ink => "M4 6H28V26H4Z",
            Paper => "M7 9H25V23H7Z",
            Ink => "M0 16L9 10V14H23V10L32 16 23 22V18H9V22Z",
        ],
        "ms:cluster" => layers![
            Ink => "M1 2H14V19H1Z M18 13H31V30H18Z M16 4H26V7H30L24 12 18 7H22V6.5H16Z",
            Paper => "M4 5H11V8H4Z M4 11H11V14H4Z M21 16H28V19H21Z M21 22H28V25H21Z",
        ],
        "azure:instance" => super::artwork("vm"),
        _ => return None,
    })
}
