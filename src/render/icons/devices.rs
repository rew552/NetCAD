//! Equipment whose outline is itself part of the pictogram. Each coloured
//! detail also has a monochrome tone for custom colours and small prints.
use super::*;

const PORTS: &str = "M4 25H8V28H4Z M10.7 25H14.7V28H10.7Z M17.3 25H21.3V28H17.3Z M24 25H28V28H24Z";
const DENSE_PORTS: &str = "M4 21H7V23.6H4Z M8.2 21H11.2V23.6H8.2Z M12.4 21H15.4V23.6H12.4Z
                           M16.6 21H19.6V23.6H16.6Z M20.8 21H23.8V23.6H20.8Z M25 21H28V23.6H25Z";
const RACK: &str = "M4 1H28Q30 1 30 3V29Q30 31 28 31H4Q2 31 2 29V3Q2 1 4 1Z
                    M0 4H2V12H0Z M30 4H32V12H30Z M0 20H2V28H0Z M30 20H32V28H30Z";
const BAYS: &str = "M5 4H9.2V11.5H5Z M11 4H15.2V11.5H11Z M17 4H21.2V11.5H17Z M23 4H27.2V11.5H23Z
                    M5 13H27V14.5H5Z";
const FILE: &str = "M5 17H9L11 19H17V27H5Z";
const BLOCK: &str = "M5 17H17V21H5Z M5 23H17V27H5Z";
const FLASH: &str = "M22 16H27L23.5 21H28L20 29L21.5 24H18Z";
const DISK: &str = "M23 17.75a4.75 4.75 0 1 1 0 9.5a4.75 4.75 0 1 1 0-9.5Z";
const HUB: &str = "M23 20.85a1.65 1.65 0 1 1 0 3.3a1.65 1.65 0 1 1 0-3.3Z";

pub(super) fn artwork(key: &str) -> Option<&'static [Layer]> {
    Some(match key {
        // A desktop window and pointer, or a server with a small console.
        "ms:windows-client" => layers![
            Ink("#003765") => "M12 22H18V27H22V30H7V27H12Z",
            Ink => "M3 2.5H28.5Q31 2.5 31 5V22Q31 24.5 28.5 24.5H3Q.5 24.5 .5 22V5Q.5 2.5 3 2.5Z",
            Paper => "M2.5 7.5H29V22.5H2.5Z M24 4H28.5V5.8H24Z",
            Ink("#38A5F1") => "M2.5 7.5H8.5V22.5H2.5Z",
            Light("#BCE8FF") => "M10 7.5H29V22.5H10Z",
            Paper => "M13 8.4L32 19.5L25.5 21.5L30 28.1L23.5 32L19.4 25.8L14 30Z",
            Ink("#003765") => "M15.6 12.5L28.9 19.5L22.5 20.7L27.55 27.6L24 29.85L19.35 22.4L16.1 26Z",
        ],
        "ms:windows-server" => layers![
            Ink => "M3 0H19Q22 0 22 3V28Q22 31 19 31H3Q0 31 0 28V3Q0 0 3 0Z",
            Paper => "M3 3H6V5.5H3Z M8 3H19V5.5H8Z M3 8H6V10.5H3Z M8 8H19V10.5H8Z",
            Paper("#83DBFF") => "M2.4 16.5H4V25.5H2.4Z",
            Paper => "M9 12H32V32H6V15Q6 12 9 12Z",
            Ink("#005FB8") => "M10 14H30Q32 14 32 16V30Q32 32 30 32H10Q8 32 8 30V16Q8 14 10 14Z",
            Paper => "M10 19H30V30H10Z M25 15.5H29.5V17H25Z",
            Ink("#38A5F1") => "M10 19H16V30H10Z",
            Light("#BCE8FF") => "M17.5 19H30V30H17.5Z",
        ],
        "cisco:catalyst-switch" => layers![
            Ink("#00BCEB") => "M.7 8.5L5 5H27L31.3 8.5Z",
            Ink => "M2.5 8.5H29.5Q31.5 8.5 31.5 10.5V27Q31.5 29 29.5 29H2.5Q.5 29 .5 27V10.5Q.5 8.5 2.5 8.5Z",
            Paper => "M4 12H22V9.8L28 13.5 22 17.2V15H4Z M28 18.4H10V16.2L4 19.9 10 23.6V21.4H28Z",
            Paper("#70E0FC") => "M4 23.5H8V26H4Z M10.7 23.5H14.7V26H10.7Z M17.3 23.5H21.3V26H17.3Z M24 23.5H28V26H24Z",
        ],
        "cisco:stackwise" => layers![
            Ink("#00BCEB") => "M6 1H26V4.2H6Z",
            Ink => "M3 6H29V9H3Z M2 11H30Q32 11 32 13V29Q32 31 30 31H2Q0 31 0 29V13Q0 11 2 11Z",
            Paper => "M4 14H22V12L28 15.5 22 19V17H4Z M28 20H10V18L4 21.5 10 25V23H28Z",
            Paper("#70E0FC") => PORTS,
        ],
        "cisco:nexus-switch" => layers![
            Ink("#00BCEB") => "M.7 6.5L5 3H27L31.3 6.5Z",
            Ink => "M2.5 6.5H29.5Q31.5 6.5 31.5 8.5V27.5Q31.5 29.5 29.5 29.5H2.5Q.5 29.5 .5 27.5V8.5Q.5 6.5 2.5 6.5Z",
            Paper => "M4 10H22V7.8L28 11.5 22 15.2V13H4Z M28 16.4H10V14.2L4 17.9 10 21.6V19.4H28Z",
            Paper("#70E0FC") => DENSE_PORTS,
            Paper => "M4 25H7V27.6H4Z M8.2 25H11.2V27.6H8.2Z M12.4 25H15.4V27.6H12.4Z
                      M16.6 25H19.6V27.6H16.6Z M20.8 25H23.8V27.6H20.8Z M25 25H28V27.6H25Z",
        ],
        "cisco:nexus-vswitch" => layers![
            Ink => "M1 11V4H9V7H4V11Z M12 4H20V7H12Z M23 4H31V11H28V7H23Z M28 21H31V28H23V25H28Z
                    M12 25H20V28H12Z M1 21H4V25H9V28H1Z M1 13H4V19H1Z M28 13H31V19H28Z",
            Ink => "M5 10H9L11.5 17 14 10H17.6L13.25 22H9.8Z",
            Ink => "M17 11.5H23V9L27 13 23 17V14.5H17Z M27 17.5H21V15.5L17 19 21 23V20.5H27Z",
        ],
        "cisco:catalyst-router" => layers![
            Ink => "M1 13Q16 2 31 13V21C31 32 1 32 1 21Z",
            Paper("#00BCEB") => "M1 15C4 24 28 24 31 15V18C28 27 4 27 1 18Z",
            Ink => "M1 12.5C1 .5 31 .5 31 12.5C31 24.5 1 24.5 1 12.5Z",
            Paper => "M16 5L21 9H18V11H14V9H11Z M16 20L11 16H14V14H18V16H21Z
                      M3.5 11H8V9L12 12.5 8 16V14H3.5Z M28.5 11H24V9L20 12.5 24 16V14H28.5Z",
        ],
        "cisco:catalyst-wlc" => layers![
            Ink => "M4 6Q16 -5 28 6L25 9Q16 1 7 9Z M9 11Q16 4 23 11L20 14Q16 10 12 14Z",
            Ink("#007E9C") => "M14.5 15H17.5V18H29V24H26V21H17.5V24H14.5V21H6V24H3V18H14.5Z",
            Ink => "M0 24H9V30H0Z M11.5 24H20.5V30H11.5Z M23 24H32V30H23Z",
        ],
        // Integrated branch router, aggregation chassis and optical transport.
        "cisco:isr" => layers![
            Ink => "M3 5H29Q32 5 32 8V24Q32 27 29 27H3Q0 27 0 24V8Q0 5 3 5Z",
            Paper => "M16 7L21 11H18V14H14V11H11Z M16 22L11 18H14V15H18V18H21Z
                      M3 13H7V10L12 14.5 7 19V16H3Z M29 13H25V10L20 14.5 25 19V16H29Z",
            Paper("#70E0FC") => "M3 22H8V24.5H3Z M10 22H13V24.5H10Z M21 22H29V24.5H21Z",
        ],
        "cisco:asr" => layers![
            Ink => "M3.4 1H28.6Q31 1 31 3.4V28.6Q31 31 28.6 31H3.4Q1 31 1 28.6V3.4Q1 1 3.4 1Z",
            Paper => "M16 3L22 8H18V13H14V8H10Z M4 12H9V9L13 14 9 19V16H4Z
                      M28 12H23V9L19 14 23 19V16H28Z M16 24L10 19H14V15H18V19H22Z",
            Paper("#75E6FF") => "M4 26H7.5V28.5H4Z M9 26H12.5V28.5H9Z M14.2 26H17.8V28.5H14.2Z
                                 M19.5 26H23V28.5H19.5Z M24.5 26H28V28.5H24.5Z",
        ],
        "cisco:ncs" => layers![
            Ink => "M2.6 4H29.4Q31.5 4 31.5 6V26Q31.5 28 29.4 28H2.6Q.5 28 .5 26V6Q.5 4 2.6 4Z",
            Paper => "M3 13H6C8 13 8 6 12 6S17 19 20 19C22 19 22 11 26 11H29V14H27
                      C24 14 24 22 20 22C14 22 15 10 12 10C11 10 10 16 6 16H3Z",
            Paper("#75E6FF") => "M4 23H7.5V25.5H4Z M9 23H12.5V25.5H9Z M14.2 23H17.8V25.5H14.2Z
                                 M19.5 23H23V25.5H19.5Z M24.5 23H28V25.5H24.5Z",
        ],
        "cisco:ncs-router" => layers![
            Ink => "M2 1H30V31H2Z M0 5H2V13H0Z M30 5H32V13H30Z M0 19H2V27H0Z M30 19H32V27H30Z",
            Paper => "M16 3L21 7H18V10H14V7H11Z M5 10H9V7L13 11.5 9 16V13H5Z
                      M27 10H23V7L19 11.5 23 16V13H27Z M16 20L11 16H14V13H18V16H21Z",
            Paper("#75E6FF") => "M5 23H9Q13 17 17 23Q20 27.5 23 23H27V26H24Q19 31 15 25Q12.5 22 10 26H5Z",
        ],
        "cisco:mds" => layers![
            Ink => "M2 2H30Q32 2 32 4V28Q32 30 30 30H2Q0 30 0 28V4Q0 2 2 2Z",
            Paper => "M6 6H15V9H9.3V12H14V15H9.3V20H6Z M26 6V9H20V17H26V20H19L17 18V8L19 6Z",
            Paper("#75E6FF") => "M4 23H8V26H4Z M10.7 23H14.7V26H10.7Z M17.3 23H21.3V26H17.3Z M24 23H28V26H24Z",
        ],
        "cisco:fi" => layers![
            Ink => "M3 8H29Q31 8 31 10V28Q31 30 29 30H3Q1 30 1 28V10Q1 8 3 8Z",
            Ink("#00BCEB") => "M2 0H12V5H9L14 10H9L4 5H2Z M20 0H30V5H28L23 10H18L23 5H20Z",
            Paper => "M5 12H9L15.5 18H16.5L23 12H27L19 21V23H13V21Z",
            Paper("#75E6FF") => PORTS,
        ],
        "cisco:meraki-ap" => layers![
            Ink => "M1 9Q16 -5 31 9L28 12Q16 1 4 12Z M6 14Q16 4 26 14L23 17Q16 10 9 17Z
                    M16 16a2.6 2.6 0 1 1 0 5.2a2.6 2.6 0 1 1 0-5.2Z",
            Ink => "M6 23H26Q31 23 31 27Q31 31 26 31H6Q1 31 1 27Q1 23 6 23Z",
            Paper("#75E6FF") => "M11 25.5H21V28.5H11Z",
        ],
        "netapp:aff" => layers![Ink => RACK, Paper => BAYS, Paper => FILE, Paper => FLASH],
        "netapp:asa" => layers![
            Ink => RACK, Paper => BAYS,
            Paper => "M5 17H11V28H5Z M13 17H19V28H13Z M21 17H27V28H21Z",
            Ink => "M6 24H10V26H6Z M14 24H18V26H14Z M22 24H26V26H22Z",
        ],
        "netapp:fas" => {
            layers![Ink => RACK, Paper => BAYS, Paper => FILE, Paper => DISK, Ink => HUB]
        }
        "netapp:e" => {
            layers![Ink => RACK, Paper => BAYS, Paper => BLOCK, Paper => DISK, Ink => HUB]
        }
        "netapp:ef" => layers![Ink => RACK, Paper => BAYS, Paper => BLOCK, Paper => FLASH],
        "netapp:storagegrid" => layers![
            Ink => "M16 0L23 3.4V12L16 16L9 12V3.4Z M7.6 16L14.6 19.4V28L7.6 32L.6 28V19.4Z
                    M24.4 16L31.4 19.4V28L24.4 32L17.4 28V19.4Z",
            Paper => "M9.5 3L16 6L22.5 3V5L17 7.7V14.6L16 15.2L15 14.6V7.7L9.5 5Z
                      M1.1 19L7.6 22L14.1 19V21L8.6 23.7V30.6L7.6 31.2L6.6 30.6V23.7L1.1 21Z
                      M17.9 19L24.4 22L30.9 19V21L25.4 23.7V30.6L24.4 31.2L23.4 30.6V23.7L17.9 21Z",
        ],
        _ => return None,
    })
}
