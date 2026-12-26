//! DrawingML connection indices are local to a preset, not a universal side number.
//! Order below: top, left, bottom, right. See ECMA-376 Part 1, presetShapeDefinitions.xml,
//! cxnLst (zero based). Only attach a midpoint with a corresponding outline site.
use crate::{AutoShape, Side, render::Geometry};

pub(super) struct Midpoints([Option<u8>; 4]);

impl Midpoints {
    pub(super) fn get(&self, side: Side) -> Option<u8> {
        self.0[match side {
            Side::Top => 0,
            Side::Left => 1,
            Side::Bottom => 2,
            Side::Right => 3,
        }]
    }

    pub(super) fn new(geometry: &Geometry) -> Option<Self> {
        use AutoShape::*;
        const RECT: [Option<u8>; 4] = [Some(0), Some(1), Some(2), Some(3)];
        const OVAL: [Option<u8>; 4] = [Some(0), Some(2), Some(4), Some(6)];
        let auto = match geometry {
            Geometry::Box | Geometry::Round => return Some(Self(RECT)),
            Geometry::Oval => return Some(Self(OVAL)),
            Geometry::AutoShape(auto) => auto,
            _ => return None,
        };
        Some(Self(match auto {
            Round1Rect
            | Diamond
            | Frame
            | Plus
            | Plaque
            | BracePair
            | BracketPair
            | Sun
            | FoldedCorner
            | QuadArrow
            | LeftRightArrowCallout
            | UpDownArrowCallout
            | QuadArrowCallout
            | FlowChartProcess
            | FlowChartDecision
            | FlowChartTerminator
            | FlowChartPredefinedProcess
            | FlowChartAlternateProcess
            | FlowChartInternalStorage
            | FlowChartPreparation
            | FlowChartOffpageConnector
            | FlowChartPunchedCard
            | FlowChartSort
            | FlowChartMagneticTape
            | FlowChartDisplay
            | FlowChartDelay
            | Star4
            | Star24
            | Star32
            | WedgeRectCallout
            | WedgeRoundRectCallout
            | Trapezoid
            | FlowChartManualOperation
            | FlowChartExtract
            | FlowChartMerge
            | FlowChartDocument
            | FlowChartManualInput
            | FlowChartPunchedTape
            | FlowChartOnlineStorage
            | VerticalScroll
            | HorizontalScroll
            | Wave
            | DoubleWave => RECT,
            Snip1Rect
            | Snip2SameRect
            | Snip2DiagRect
            | SnipRoundRect
            | Round2SameRect
            | Round2DiagRect
            | Pie
            | BorderCallout1
            | BorderCallout2
            | BorderCallout3
            | AccentBorderCallout1
            | AccentBorderCallout2
            | AccentBorderCallout3
            | Callout1
            | Callout2
            | Callout3
            | AccentCallout1
            | AccentCallout2
            | AccentCallout3
            | ActionButtonBlank
            | ActionButtonBackPrevious
            | ActionButtonForwardNext
            | ActionButtonBeginning
            | ActionButtonEnd
            | ActionButtonHome
            | ActionButtonHelp
            | ActionButtonInformation
            | ActionButtonReturn
            | ActionButtonMovie
            | ActionButtonDocument
            | ActionButtonSound
            | NonIsoscelesTrapezoid
            | FlowChartOfflineStorage
            | Cloud
            | MathPlus
            | MathMinus
            | MathDivide => [Some(3), Some(2), Some(1), Some(0)],
            Donut
            | SmileyFace
            | NoSmoking
            | FlowChartConnector
            | FlowChartSummingJunction
            | FlowChartOr => OVAL,
            Teardrop | Bevel | Star8 => [Some(6), Some(4), Some(2), Some(0)],
            Can | FlowChartMagneticDisk => [Some(1), Some(2), Some(3), Some(4)],
            Triangle => [Some(0), Some(1), Some(3), Some(5)],
            RtTriangle => [Some(5), Some(1), Some(3), Some(5)],
            Parallelogram => [Some(0), Some(5), Some(4), Some(2)],
            CloudCallout => [Some(3), Some(0), Some(1), Some(2)],
            FlowChartInputOutput => [Some(1), Some(2), Some(4), Some(5)],
            FlowChartMagneticDrum => [Some(0), Some(1), Some(2), Some(4)],
            Star12 => [Some(10), Some(7), Some(4), Some(1)],
            Star16 => [Some(14), Some(10), Some(6), Some(2)],
            UpArrow | DownArrow | UpArrowCallout | DownArrowCallout | FlowChartCollate => {
                [Some(0), None, Some(2), None]
            }
            RightArrow
            | LeftArrow
            | StripedRightArrow
            | HomePlate
            | RightArrowCallout
            | LeftArrowCallout
            | FlowChartMultidocument
            | Chevron
            | Moon => [None, Some(1), None, Some(3)],
            Heart => [Some(0), None, Some(1), None],
            Pentagon => [Some(0), None, Some(3), None],
            Hexagon | LeftRightArrow => [None, Some(3), None, Some(0)],
            Heptagon | Star7 => [Some(6), None, None, None],
            Decagon => [None, Some(6), None, Some(1)],
            PieWedge => [None, None, Some(1), Some(0)],
            HalfFrame => [Some(3), Some(2), None, None],
            Corner => [None, Some(2), Some(1), None],
            LeftBracket | LeftBrace => [None, Some(1), None, None],
            RightBrace => [None, None, None, Some(1)],
            RightBracket => [None, None, None, Some(2)],
            UpDownArrow => [Some(0), None, Some(4), None],
            LeftRightUpArrow | Star5 | Ribbon2 | EllipseRibbon2 => [Some(0), None, None, None],
            NotchedRightArrow => [None, None, None, Some(3)],
            Star6 => [Some(5), None, Some(2), None],
            Star10 => [Some(8), None, Some(3), None],
            Ribbon | EllipseRibbon => [None, None, Some(2), None],
            WedgeEllipseCallout => [Some(0), None, Some(3), Some(5)],
            // Preserve the line's coordinates without inventing a connection.
            _ => [None; 4],
        }))
    }
}
