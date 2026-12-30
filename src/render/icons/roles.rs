// Original silhouettes for cloud services and infrastructure. The role stays
// recognizable across providers, including in a single-colour export.
use super::*;

// These frames identify NetCAD libraries, not official logos. The inset
// keeps the symbol clear of every cut corner at palette size.
pub(super) fn frame_for(pack: &str) -> Option<&'static [Layer]> {
    Some(match pack {
        "aws" => layers![
            Ink => "M0 0H25V7H32V32H0Z",
            Mid => "M27 0L32 5H27Z",
        ],
        "azure" => layers![ Ink => "M0 8L8 0H32V24L24 32H0Z" ],
        "gcp" => layers![ Ink => "M16 0a16 16 0 1 1 0 32a16 16 0 1 1 0-32Z" ],
        "oci" => layers![ Ink => "M1 7L16 0 31 7V25L16 32 1 25Z" ],
        "ms" => layers![ Ink => "M0 0H32V28H0Z M0 30H15V32H0Z M17 30H32V32H17Z" ],
        "vmware" => layers![
            Mid => "M0 0H27V27H0Z",
            Ink => "M4 4H32V32H4Z",
        ],
        "cisco" => layers![ Ink => "M7 2H25Q32 2 32 9V23Q32 30 25 30H7Q0 30 0 23V9Q0 2 7 2Z" ],
        "netapp" => layers![ Ink => "M0 0H32V32H23V28H9V32H0Z" ],
        _ => return None,
    })
}

pub(super) fn artwork(key: &str) -> Option<&'static [Layer]> {
    Some(match key {
        // Endpoints.
        "laptop" => layers![
            Ink => "M4 4H28V23H4Z M4 24H28L32 28Q32 29 30 29H2Q0 29 0 28Z",
            Paper => "M7 7H25V20H7Z M12 24H20V26H12Z",
            Light => "M9 18L23 9V18Z",
        ],
        "mobile" => layers![
            Ink => "M10 1H22Q25 1 25 4V28Q25 31 22 31H10Q7 31 7 28V4Q7 1 10 1Z",
            Light => "M10 5H22V24H10Z",
            Paper => "M11 6H20L11 20Z M13 26H19V28H13Z",
        ],
        "printer" => layers![
            Ink => "M7 1H25V9H22V4H10V9H7Z M3 10H29Q31 10 31 13V24H26V31H6V24H1V13Q1 10 3 10Z",
            Paper => "M9 20H23V28H9Z M22 13H27V16H22Z",
            Mid => "M11 23H21V25H11Z",
        ],
        "camera" => layers![
            Ink => "M1 6L27 1 31 7 8 14Z M6 16L25 10 27 16 9 22Z M13 22L17 21V25H26V21H30V31H26V29H13Z",
            Mid => "M1 12L4 11 7 19 4 21Z",
        ],
        "iot" => layers![
            Ink => "M16 10a6 6 0 1 1 0 12a6 6 0 1 1 0-12Z M5 5L8 8Q1 16 8 24L5 27Q-4 16 5 5Z M27 5Q36 16 27 27L24 24Q31 16 24 8Z",
            Mid => "M10 4H22L20 7H12Z M10 28L12 25H20L22 28Z",
        ],
        "building" => layers![
            Ink => "M2 12L16 2 30 12V16L27 14V30H5V14L2 16Z",
            Paper => "M9 14H13V18H9Z M19 14H23V18H19Z M13 22H19V30H13Z",
        ],
        // Switching and WAN.
        "core" => layers![
            Ink => "M16 0L32 16 16 32 0 16Z",
            Paper => "M16 5L21 11H18V14H21V11L27 16 21 21V18H18V21H21L16 27 11 21H14V18H11V21L5 16 11 11V14H14V11H11Z",
        ],
        "stack" => layers![
            Ink => "M3 2H29V10H3Z M3 12H29V20H3Z M3 22H29V30H3Z",
            Paper => "M6 5H16V7H6Z M6 15H16V17H6Z M6 25H16V27H6Z M23 4H26V8H23Z M23 14H26V18H23Z M23 24H26V28H23Z",
            Mid => "M0 5H3V27H0Z M29 5H32V27H29Z",
        ],
        "edge" => layers![
            Ink => "M3 2H9V30H3Z M12 8H21V2L31 11 21 20V14H12Z M12 22H27V28H12Z",
        ],
        "sdwan" => layers![
            Ink => "M1 4H10V13H1Z M1 19H10V28H1Z M22 11H31V21H22Z M10 7H15L22 14V18L14 10H10Z M10 22H14L17 19 20 22 15 26H10Z",
            Mid => "M20 2H30V6H20Z M20 26H30V30H20Z",
        ],
        "fabric" => layers![
            Ink => "M3 2H14V9H3Z M18 2H29V9H18Z M1 23H10V30H1Z M12 23H20V30H12Z M22 23H31V30H22Z",
            Mid => "M7 9H10L7 23H4Z M22 9H25L28 23H25Z M9 9H13L21 23H17Z M19 9H23L15 23H11Z",
        ],
        "nic" => layers![
            Ink => "M1 3H6V7H30V24H6V29H2V7H1Z M10 25H26V29H10Z",
            Paper => "M7 11H16V20H7Z M21 10H27V13H21Z M21 17H27V20H21Z",
            Mid => "M9 13H14V17H9Z",
        ],
        "leaf" => layers![
            Ink => "M2 12H30V22H2Z M5 6L10 1 15 6H12V11H8V6Z M17 6L22 1 27 6H24V11H20V6Z M5 23H9V30H5Z M14 23H18V30H14Z M23 23H27V30H23Z",
            Paper => "M6 15H26V18H6Z",
        ],
        "access" => layers![
            Ink => "M1 6H31V20H1Z M4 23H10V29H4Z M13 23H19V29H13Z M22 23H28V29H22Z",
            Paper => "M5 10H10V16H5Z M13 10H19V16H13Z M22 10H27V16H22Z",
        ],
        // Places and network boundaries.
        "region" => layers![
            Ink => "M16 1C3 1 1 14 9 23L16 31 23 23C31 14 29 1 16 1Z",
            Paper => "M16 6a6 6 0 1 1 0 12a6 6 0 1 1 0-12Z",
        ],
        "zone" => layers![
            Ink => "M1 1H13V4H4V13H1Z M19 1H31V13H28V4H19Z M28 19H31V31H19V28H28Z M1 19H4V28H13V31H1Z M7 7H14V14H7Z M18 7H25V14H18Z M7 18H14V25H7Z M18 18H25V25H18Z",
        ],
        "dedicated" => layers![
            Ink => "M1 9H8V23H1Z M24 9H31V23H24Z M8 11H24V15H8Z M8 18H24V22H8Z",
            Mid => "M10 4H22V7H10Z M10 26H22V29H10Z",
        ],
        "gateway" => layers![
            Ink => "M3 29V13C3 -3 29 -3 29 13V29H24V13C24 3 8 3 8 13V29Z M11 15H16V10L23 17 16 24V19H11Z",
        ],
        "nat" => layers![
            Ink => "M11 2H21V30H11Z M1 6H10V10H1Z M1 14H10V18H1Z M1 22H10V26H1Z M22 14H26V10L32 16 26 22V18H22Z",
            Paper => "M14 6H18V11H14Z M14 21H18V26H14Z",
        ],
        "transit" => layers![
            Ink => "M16 7L25 16 16 25 7 16Z M12 1H20V8H12Z M12 24H20V31H12Z M1 12H8V20H1Z M24 12H31V20H24Z",
            Paper => "M16 12L20 16 16 20 12 16Z",
        ],
        "vnet" => layers![
            Ink => "M2 2H12V12H2Z M20 2H30V12H20Z M11 20H21V30H11Z M12 5H20V9H12Z M4 12H8V15L13 20H9L4 16Z M24 12H28V16L23 20H19L24 15Z",
        ],
        "subnet" => layers![
            Ink => "M2 3H30V10H2Z M14 10H18V14H28V21H24V18H8V21H4V14H14Z M2 21H10V30H2Z M22 21H30V30H22Z",
            Mid => "M12 21H20V30H12Z",
        ],
        "public" => layers![
            Ink => "M2 11H11V15H6V27H26V15H21V11H30V31H2Z M8 9L16 1 24 9H18V21H14V9Z",
        ],
        "private" => layers![
            Ink => "M3 2H29V30H3Z",
            Paper => "M8 14H10V11C10 3 22 3 22 11V14H24V25H8Z",
            Ink => "M13 14V11C13 7 19 7 19 11V14Z M14 17H18V22H14Z",
        ],
        "peer" => layers![
            Ink => "M2 5H12V15H2Z M20 17H30V27H20Z M14 8H23V4L31 10 23 16V12H14Z M18 20V24H9V28L1 22 9 16V20Z",
        ],
        "route" => layers![
            Ink => "M2 3H30V29H2Z",
            Paper => "M5 7H10V11H5Z M5 14H10V18H5Z M5 21H10V25H5Z M13 7H26V11H13Z M13 14H20V18H13Z M13 21H24V25H13Z",
        ],
        "endpoint" => layers![
            Ink => "M1 14H11C13 3 31 4 31 16S13 29 11 18H1Z",
            Paper => "M21 11a5 5 0 1 1 0 10a5 5 0 1 1 0-10Z",
        ],
        "vnic" => layers![
            Ink => "M1 6H31V24H1Z M8 26H24V30H8Z",
            Paper => "M5 10H13V20H5Z M15 10H19L22 17 25 10H29L24 21H20Z",
        ],
        "ip" => layers![
            Ink => "M1 7H31V25H1Z",
            Paper => "M5 15H8V19H5Z M11 15H14V19H11Z M17 15H20V19H17Z M23 15H26V19H23Z",
        ],
        "link" => layers![
            Ink => "M10 13L18 5C27 -4 37 9 28 17L22 23 19 20 25 14C30 9 24 4 21 8L13 16Z M22 19L14 27C5 36 -5 23 4 15L10 9 13 12 7 18C2 23 8 28 11 24L19 16Z",
        ],
        // Application delivery.
        "cdn" => layers![
            Ink => "M16 1L31 9 16 17 1 9Z M1 12L14 19V31L1 24Z M18 19L31 12V24L18 31Z",
            Paper => "M11 9L16 6 21 9 16 12Z",
            Mid => "M1 1H6V5H1Z M26 1H31V5H26Z",
        ],
        "waf" => layers![
            Ink => "M1 3H31V29H1Z",
            Paper => "M4 9H28V26H4Z M5 5H8V7H5Z M10 5H13V7H10Z",
            Ink => "M6 11H14V15H6Z M16 11H26V15H16Z M6 17H10V21H6Z M12 17H20V21H12Z M22 17H26V21H22Z M6 23H14V26H6Z M16 23H26V26H16Z",
        ],
        "api" => layers![
            Ink => "M8 5L11 9 5 16 11 23 8 27 0 16Z M24 5L32 16 24 27 21 23 27 16 21 9Z M18 2H22L14 30H10Z",
        ],
        "l7" => layers![
            Ink => "M9 2H23V10H9Z M14 10H18V13H28V21H24V17H18V21H14V17H8V21H4V13H14Z M1 21H10V30H1Z M12 21H20V30H12Z M22 21H31V30H22Z",
            Paper => "M12 5H20V7H12Z",
        ],
        "l4" => layers![
            Ink => "M1 10H9V22H1Z M9 14H13V4H21V8H17V14H21V18H17V24H21V28H13V18H9Z M22 2H31V10H22Z M22 12H31V20H22Z M22 22H31V30H22Z",
        ],
        "bastion" => layers![
            Ink => "M2 2H8V8H13V2H19V8H24V2H30V13H27V30H19V22C19 18 13 18 13 22V30H5V13H2Z",
            Paper => "M9 12H13V16H9Z M19 12H23V16H19Z",
        ],
        "global" => layers![
            Ink => "M16 1a10 10 0 1 1 0 20a10 10 0 1 1 0-20Z M3 22H29V30H22V26H10V30H3Z",
            Paper => "M9 9H13L15 4H17L19 9H23V13H19L17 18H15L13 13H9Z",
        ],
        "ddos" => layers![
            Ink => "M14 2H19V14Q19 21 30 25L28 30Q14 25 14 15Z M2 3H8V1L13 6 8 11V8H2Z M2 14H8V12L13 17 8 22V19H2Z M2 25H9L12 30H2Z",
            Mid => "M22 4H30V18H22Z",
        ],
        // Operations.
        "logs" => layers![
            Ink => "M5 1H20L28 9V31H5Z",
            Paper => "M19 3L26 10H19Z M9 12H17V15H9Z M9 18H24V21H9Z M9 24H21V27H9Z",
        ],
        "alarm" => layers![
            Ink => "M14 1H18V4Q26 5 26 15V19L30 24H2L6 19V15Q6 5 14 4Z M11 26H21Q20 31 16 31Q12 31 11 26Z",
            Paper => "M10 16Q10 9 15 8V11Q13 12 13 16Z",
        ],
        "audit" => layers![
            Ink => "M4 4H9V9H23V4H28V31H4Z M11 1H21V7H11Z",
            Paper => "M8 20L11 17 15 21 22 13 25 16 15 26Z",
        ],
        "trace" => layers![
            Ink => "M1 2H12V8H1Z M5 9H9V13H23V19H5Z M12 20H16V24H31V30H12Z",
            Mid => "M16 2H30V8H16Z M25 13H30V19H25Z",
        ],
        "dashboard" => layers![
            Ink => "M1 3H14V15H1Z M17 3H31V9H17Z M1 18H14V29H1Z M17 12H31V29H17Z",
            Paper => "M5 7H10V11H5Z M20 22H23V26H20Z M25 16H28V26H25Z",
        ],
        "dhcp" => layers![
            Ink => "M2 1H30V11H2Z M14 12H18V18H23L16 24 9 18H14Z M2 25H9V31H2Z M13 25H19V31H13Z M23 25H30V31H23Z",
            Paper => "M5 4H9V8H5Z M12 4H16V8H12Z M19 4H23V8H19Z",
        ],
        // Access, credentials and security.
        "iam" => layers![
            Ink => "M1 5H31V27H1Z",
            Paper => "M10 9a4 4 0 1 1 0 8a4 4 0 1 1 0-8Z M4 23Q4 18 10 18Q16 18 16 23Z M18 10H28V13H18Z M18 17H25V20H18Z",
        ],
        "directory" => layers![
            Ink => "M16 1a6 6 0 1 1 0 12a6 6 0 1 1 0-12Z M14 13H18V16H29V21H26V19H6V21H3V16H14Z M5 21a4.5 4.5 0 1 1 0 9a4.5 4.5 0 1 1 0-9Z M16 21a4.5 4.5 0 1 1 0 9a4.5 4.5 0 1 1 0-9Z M27 21a4.5 4.5 0 1 1 0 9a4.5 4.5 0 1 1 0-9Z",
        ],
        "key" => layers![
            Ink => "M13 11C13 0 31 -3 31 10C31 17 26 21 20 19L17 22H13V26H9V30H1V23Z",
            Paper => "M23 6a3.5 3.5 0 1 1 0 7a3.5 3.5 0 1 1 0-7Z",
        ],
        "secret" => layers![
            Ink => "M2 2H30V30H2Z",
            Paper => "M14 6a10 10 0 1 1 0 20a10 10 0 1 1 0-20Z M26 9H28V14H26Z M26 18H28V23H26Z",
            Ink => "M12 9H16V14H21V18H16V23H12V18H7V14H12Z",
        ],
        "cert" => layers![
            Ink => "M1 3H31V23H28V6H5V19H11V23H1Z M13 18L16 13 21 12 26 15 27 20 23 23 25 31 20 28 15 31 17 23Z",
            Mid => "M7 9H16V12H7Z",
        ],
        "sg" => layers![
            Ink => "M1 1H31V16Q29 26 16 31Q3 26 1 16Z",
            Paper => "M6 6H13V13H6Z M19 6H26V13H19Z M13 16H19V24H13Z",
        ],
        "acl" => layers![
            Ink => "M1 7L4 4 7 7 12 1 15 4 7 13Z M17 5H31V10H17Z M1 19L4 16 8 20 12 16 15 19 11 23 15 27 12 30 8 26 4 30 1 27 5 23Z M17 21H31V26H17Z",
        ],
        "detect" => layers![
            Ink => "M1 16Q16 -6 31 16Q16 38 1 16Z",
            Paper => "M16 9a7 7 0 1 1 0 14a7 7 0 1 1 0-14Z",
            Ink => "M16 12a4 4 0 1 1 0 8a4 4 0 1 1 0-8Z",
        ],
        "policy" => layers![
            Ink => "M3 1H23V12H19V5H7V26H14V30H3Z M11 9H18V12H11Z M11 15H15V18H11Z M16 15H31V22Q30 27 23 31Q16 27 16 22Z",
            Paper => "M22 18H25V24H22Z",
        ],
        "mfa" => layers![
            Ink => "M2 1H20V14H16V5H6V25H14V30H2Z M16 16H31V30H16Z",
            Paper => "M18 23L20 21 23 24 28 19 30 21 23 28Z",
            Mid => "M8 10H12V14H8Z M8 17H12V21H8Z",
        ],
        "gateway-fw" => layers![
            Ink => "M1 5H14V12H1Z M16 5H31V12H16Z M1 14H7V21H1Z M25 14H31V21H25Z M1 23H14V30H1Z M16 23H31V30H16Z M9 16H17V13L24 18 17 22V20H9Z",
        ],
        // Compute and virtual infrastructure.
        "instance" => layers![
            Ink => "M5 5H27V27H5Z M8 1H12V5H8Z M14 1H18V5H14Z M20 1H24V5H20Z M8 27H12V31H8Z M14 27H18V31H14Z M20 27H24V31H20Z M1 8H5V12H1Z M1 14H5V18H1Z M1 20H5V24H1Z M27 8H31V12H27Z M27 14H31V18H27Z M27 20H31V24H27Z",
            Paper => "M10 10H22V22H10Z",
            Mid => "M13 13H19V19H13Z",
        ],
        "scale" => layers![
            Ink => "M11 11H21V21H11Z M1 1H12V5H8L11 8 8 11 5 8V12H1Z M20 1H31V12H27V8L24 11 21 8 24 5H20Z M1 20H5V24L8 21 11 24 8 27H12V31H1Z M27 20H31V31H20V27H24L21 24 24 21 27 24Z",
        ],
        "cluster" => layers![
            Ink => "M16 0L24 5V13L16 18 8 13V5Z M7 15L14 20V28L7 32 0 28V20Z M25 15L32 20V28L25 32 18 28V20Z",
            Paper => "M16 5L20 8 16 11 12 8Z M4 22H10V25H4Z M22 22H28V25H22Z",
        ],
        "vdi" => layers![
            Ink => "M1 3H31V23H19V26H24V30H8V26H13V23H1Z",
            Paper => "M4 6H28V20H4Z",
            Ink => "M9 9H23V18H9Z",
            Light => "M12 12H20V15H12Z",
        ],
        "manager" => layers![
            Ink => "M1 3H31V24H25V9H5V20H9V24H1Z M17 11a4 4 0 1 1 0 8a4 4 0 1 1 0-8Z M10 29Q10 21 17 21Q24 21 24 29Z",
            Paper => "M5 5H8V7H5Z M10 5H13V7H10Z",
        ],
        "migration" => layers![
            Ink => "M1 4H17V12H13V8H5V17H11V21H1Z M21 11H31V28H15V22H19V24H27V15H21Z M8 14H15V9L23 16 15 23V18H8Z",
        ],
        // Runtimes, images and applications.
        "container" => layers![
            Ink => "M1 5H31V27H1Z",
            Paper => "M5 9H8V23H5Z M11 9H14V23H11Z M18 9H21V23H18Z M24 9H27V23H24Z",
        ],
        "k8s" => layers![
            Ink => "M16 0L30 8V24L16 32 2 24V8Z",
            Paper => "M14 5H18V12L24 8 26 12 20 16 26 20 24 24 18 20V27H14V20L8 24 6 20 12 16 6 12 8 8 14 12Z",
            Ink => "M16 13a3 3 0 1 1 0 6a3 3 0 1 1 0-6Z",
        ],
        "pod" => layers![
            Ink => "M1 16Q1 5 12 5H20Q31 5 31 16Q31 27 20 27H12Q1 27 1 16Z",
            Paper => "M6 11H14V21H6Z M18 11H26V21H18Z",
        ],
        "registry" => layers![
            Ink => "M6 1H26V8H6Z M3 10H29V17H3Z M1 19H31V31H1Z",
            Paper => "M11 22H21V26H11Z",
        ],
        "function" => layers![
            Ink => "M16 1H27L19 13H29L9 31 13 19H3Z",
        ],
        "web" => layers![
            Ink => "M1 3H31V29H1Z",
            Paper => "M4 11H28V26H4Z M5 6H8V8H5Z M10 6H13V8H10Z",
            Ink => "M7 14H14V23H7Z M17 14H25V17H17Z M17 20H23V23H17Z",
        ],
        "jobs" => layers![
            Ink => "M2 5H30V30H2Z M7 1H11V5H7Z M21 1H25V5H21Z",
            Paper => "M5 11H27V27H5Z",
            Ink => "M12 13L22 19 12 25Z",
        ],
        "runtime" => layers![
            Ink => "M1 8L16 1 31 8V24L16 31 1 24Z",
            Paper => "M11 8L24 16 11 24Z",
        ],
        // Storage.
        "object" => layers![
            Ink => "M2 7C2 0 30 0 30 7L26 27C25 32 7 32 6 27Z",
            Paper => "M6 7C6 4 26 4 26 7C26 10 6 10 6 7Z M12 15H20V23H12Z",
        ],
        "block" => layers![
            Ink => "M1 6H20V25H1Z M22 6H31V15H22Z M22 17H31V25H22Z",
            Paper => "M5 10H16V21H5Z",
            Mid => "M8 13H13V18H8Z",
        ],
        "files" => layers![
            Ink => "M1 5H13L17 9H30V12H6L3 24V13H1Z M7 14H32L28 28H3Z",
            Paper => "M12 18H23V21H12Z",
        ],
        "archive" => layers![
            Ink => "M1 3H31V10H1Z M4 12H28V29H4Z",
            Paper => "M11 15H21V19H11Z",
        ],
        "snapshot" => layers![
            Ink => "M1 8H9L12 3H20L23 8H31V28H1Z",
            Paper => "M16 10a8 8 0 1 1 0 16a8 8 0 1 1 0-16Z",
            Ink => "M16 13a5 5 0 1 1 0 10a5 5 0 1 1 0-10Z",
        ],
        "replica" => layers![
            Ink => "M1 3H13V15H1Z M19 17H31V29H19Z M15 6H27V11H31L25 16 19 11H23V10H15Z M17 26H5V21H1L7 16 13 21H9V22H17Z",
            Paper => "M5 7H9V11H5Z M23 21H27V25H23Z",
        ],
        "array" => layers![
            Ink => "M2 2H30V14H2Z M2 18H30V30H2Z",
            Paper => "M5 5H15V11H5Z M18 5H22V11H18Z M24 5H27V11H24Z M5 21H15V27H5Z M18 21H22V27H18Z M24 21H27V27H24Z",
        ],
        // Data services.
        "sql" => layers![
            Ink => "M3 6C3 0 29 0 29 6V26C29 32 3 32 3 26Z",
            Paper => "M7 6C7 4 25 4 25 6C25 9 7 9 7 6Z M7 12H12V17H7Z M15 12H25V17H15Z M7 20H12V25H7Z M15 20H25V25H15Z",
        ],
        "nosql" => layers![
            Ink => "M1 6L8 2 15 6V14L8 18 1 14Z M17 6L24 2 31 6V14L24 18 17 14Z M9 21L16 17 23 21V28L16 32 9 28Z",
            Paper => "M5 8H11V12H5Z M21 8H27V12H21Z M13 22H19V26H13Z",
        ],
        "cache" => layers![
            Ink => "M4 6C4 0 28 0 28 6V26C28 32 4 32 4 26Z",
            Paper => "M11 7H21L16 14H24L11 27 14 18H8Z",
        ],
        "warehouse" => layers![
            Ink => "M1 10L16 1 31 10V30H26V14H6V30H1Z M8 16H24V21H8Z M8 23H24V29H8Z",
            Paper => "M12 8H20V11H12Z",
        ],
        "lake" => layers![
            Ink => "M1 12Q8 5 16 11Q23 16 31 10V16Q24 22 16 17Q8 11 1 18Z M1 22Q8 15 16 21Q23 26 31 20V26Q24 32 16 27Q8 21 1 28Z",
            Mid => "M6 1H12V6H6Z M18 3H24V9H18Z",
        ],
        "search" => layers![
            Ink => "M13 1A12 12 0 0 1 23 19L31 27 27 31 19 23A12 12 0 1 1 13 1Z",
            Paper => "M13 5a8 8 0 1 1 0 16a8 8 0 1 1 0-16Z",
        ],
        "etl" => layers![
            Ink => "M1 2H31L19 17V26L12 31V17Z",
            Paper => "M8 6H24L21 10H11Z",
        ],
        "analytics" => layers![
            Ink => "M1 26H31V30H1Z M3 15H9V24H3Z M13 9H19V24H13Z M23 2H29V24H23Z",
        ],
        "ai" => layers![
            Ink => "M14 3Q19 2 20 8Q29 6 27 16Q33 24 23 26Q20 31 17 28V21H22V17H17V11H14V28Q7 31 6 25Q0 23 4 16Q1 8 9 8Q10 3 14 3Z",
            Paper => "M8 11H12V15H8Z M6 19H12V22H6Z M20 11H24V15H20Z",
        ],
        // Messaging.
        "queue" => layers![
            Ink => "M1 4H31V8H1Z M1 24H31V28H1Z M1 11H8V21H1Z M11 11H18V21H11Z M21 13H25V10L32 16 25 22V19H21Z",
        ],
        "topic" => layers![
            Ink => "M1 12H12L26 3V28L12 20H1Z M6 21H11L14 30H8Z M28 10Q35 16 28 22Z",
            Paper => "M17 13L22 10V21L17 18Z",
        ],
        "event" => layers![
            Ink => "M1 2H10V10H1Z M22 2H31V10H22Z M1 14H31V18H1Z M11 22H21V30H11Z M4 10H8V14H4Z M24 10H28V14H24Z M14 18H18V22H14Z",
        ],
        "stream" => layers![
            Ink => "M1 7H9L13 2 20 12 23 7H31V11H25L20 18 13 8 11 11H1Z M1 20H9L13 15 20 25 23 20H31V24H25L20 31 13 21 11 24H1Z",
        ],
        "mail" => layers![
            Ink => "M1 5H31V27H1Z",
            Paper => "M3 7H7L16 15 25 7H29L16 20Z M4 23L10 17 12 19 7 24H4Z M28 23V24H25L20 19 22 17Z",
        ],
        "workflow" => layers![
            Ink => "M2 2H13V12H2Z M19 19H30V30H19Z M13 5H27V14H31L25 19 19 14H23V9H13Z M5 16H10V27H5Z M11 22H16V27H11Z",
        ],
        "chat" => layers![
            Ink => "M1 3H23V18H11L5 24V18H1Z M25 10H31V25H27V31L20 25H11V21H25Z",
            Paper => "M4 9H7V12H4Z M10 9H13V12H10Z M16 9H19V12H16Z",
        ],
        // Management and development.
        "account" => layers![
            Ink => "M16 1a15 15 0 1 1 0 30a15 15 0 1 1 0-30Z",
            Paper => "M16 5a5 5 0 1 1 0 10a5 5 0 1 1 0-10Z M6 23Q16 10 26 23Q16 32 6 23Z",
        ],
        "group" => layers![
            Ink => "M1 1H12V5H5V27H12V31H1Z M20 1H31V31H20V27H27V5H20Z M9 10H15V16H9Z M17 10H23V16H17Z M13 18H19V24H13Z",
        ],
        "config" => layers![
            Ink => "M1 5H6V2H13V5H31V9H13V12H6V9H1Z M1 14H20V11H27V14H31V18H27V21H20V18H1Z M1 23H9V20H16V23H31V27H16V30H9V27H1Z",
        ],
        "iac" => layers![
            Ink => "M2 2H30V30H2Z",
            Paper => "M4 5H28V10H4Z M11 12L14 15 9 20 14 25 11 28 4 20Z M21 12L28 20 21 28 18 25 23 20 18 15Z",
        ],
        "git" => layers![
            Ink => "M8 1a5 5 0 1 1 0 10a5 5 0 1 1 0-10Z M8 21a5 5 0 1 1 0 10a5 5 0 1 1 0-10Z M24 1a5 5 0 1 1 0 10a5 5 0 1 1 0-10Z M6 11H10V15H17Q22 15 22 11H26Q26 20 17 20H10V21H6Z",
        ],
        "pipeline" => layers![
            Ink => "M1 7H8L14 16 8 25H1L7 16Z M11 7H18L24 16 18 25H11L17 16Z M21 7H26L32 16 26 25H21L27 16Z",
        ],
        // Rack equipment.
        "fiber" => layers![
            Ink => "M1 3H10V13H1Z M11 6H19V10H11Z M1 19H10V29H1Z M11 22H19V26H11Z M19 6Q31 6 31 16Q31 26 19 26V22Q27 22 27 16Q27 10 19 10Z",
        ],
        "power" => layers![
            Ink => "M7 1H12V10H7Z M20 1H25V10H20Z M4 11H28V16Q28 24 19 25V31H13V25Q4 24 4 16Z",
            Paper => "M8 14H24V17H8Z",
        ],
        _ => return None,
    })
}
