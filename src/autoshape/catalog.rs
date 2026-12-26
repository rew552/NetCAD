//! DrawingML preset names paired with original NetCAD outlines.
use super::*;

macro_rules! gallery {
    ($($group:literal { $($key:ident $office:ident $name:literal => $path:expr,)* })*) => {
        #[derive(Clone,Copy,Debug,PartialEq,Eq,Hash,Serialize,Deserialize,JsonSchema)]
        #[serde(rename_all="camelCase")]
        pub enum AutoShape { $($($key,)*)* }

        impl AutoShape {
            pub const ALL:&'static [Self]=&[$($(Self::$key,)*)*];
            pub const GROUPS:&'static [&'static str]=&[$($group,)*];
            pub const fn office(self)->&'static str{match self {$($(Self::$key => stringify!($office),)*)*}}
            pub const fn name(self)->&'static str{match self {$($(Self::$key => $name,)*)*}}
            pub const fn group(self)->&'static str{match self {$($(Self::$key => $group,)*)*}}
            pub(super) fn path(self)->BezPath{
                use AutoShape::*;
                match self {$($($key => $path,)*)*}
            }
        }
    }
}

const BOX: &str = "M0 0H100V100H0Z";
const ROUND: &str = "M0 50A50 50 0 1 0 100 50A50 50 0 1 0 0 50Z";
fn with_detail(body: &str, detail: &str) -> BezPath {
    let mut p = path(body);
    p.extend(path(detail));
    p
}
fn cloud() -> BezPath {
    path(
        "M14 78C-4 80 -6 51 6 44Q-1 14 26 19C36 -4 63 -5 71 15Q98 9 96 42C108 59 98 85 83 82Q73 106 52 91Q24 111 14 78Z M6 44Q12 40 18 43 M26 19Q31 18 34 24 M64 22Q66 17 71 15 M96 42Q91 37 86 38 M83 82Q79 84 75 82 M14 78Q13 73 15 67",
    )
}
fn thought() -> BezPath {
    let mut p = Affine::scale_non_uniform(1., 0.78) * cloud();
    p.extend(path(
        "M20 81A6 6 0 1 0 32 81A6 6 0 1 0 20 81Z M10 94A4 4 0 1 0 18 94A4 4 0 1 0 10 94Z",
    ));
    p
}
fn sun() -> BezPath {
    let mut p = Affine::translate((24., 24.)) * Affine::scale(0.52) * path(ROUND);
    for i in 0..8 {
        p.extend(
            Affine::rotate_about(i as f64 * std::f64::consts::FRAC_PI_4, (50., 50.))
                * path("M50 0L59 17H41Z"),
        );
    }
    p
}
fn callout(count: usize, accent: bool, border: bool) -> BezPath {
    let mut p = if border {
        path("M34 0H100V76H34Z")
    } else {
        BezPath::new()
    };
    if accent {
        p.extend(path("M28 0V76"));
    }
    p.extend(path(match count {
        1 => "M28 20L0 100",
        2 => "M28 20L6 32L0 100",
        _ => "M28 20H6V90L0 100",
    }));
    p
}

gallery! {
    "四角形" {
        Snip1Rect snip1Rect "角を切った四角形" => path("M0 0H78L100 22V100H0Z"),
        Snip2SameRect snip2SameRect "上の角を切った四角形" => path("M0 22L22 0H78L100 22V100H0Z"),
        Snip2DiagRect snip2DiagRect "対角を切った四角形" => path("M0 0H78L100 22V100H22L0 78Z"),
        SnipRoundRect snipRoundRect "角丸と切り取り" => path("M0 22Q0 0 22 0H78L100 22V100H0Z"),
        Round1Rect round1Rect "一つの角を丸めた四角形" => path("M0 0H78Q100 0 100 22V100H0Z"),
        Round2SameRect round2SameRect "上の角を丸めた四角形" => path("M0 22Q0 0 22 0H78Q100 0 100 22V100H0Z"),
        Round2DiagRect round2DiagRect "対角を丸めた四角形" => path("M0 0H78Q100 0 100 22V100H22Q0 100 0 78Z"),
    }
    "基本図形" {
        Triangle triangle "二等辺三角形" => path("M50 0L100 100H0Z"),
        RtTriangle rtTriangle "直角三角形" => path("M0 0L100 100H0Z"),
        Diamond diamond "ひし形" => path("M50 0L100 50L50 100L0 50Z"),
        Parallelogram parallelogram "平行四辺形" => path("M20 0H100L80 100H0Z"),
        Trapezoid trapezoid "台形" => path("M20 0H80L100 100H0Z"),
        NonIsoscelesTrapezoid nonIsoscelesTrapezoid "不等辺台形" => path("M25 0H90L100 100H0Z"),
        Pentagon pentagon "五角形" => polygon(5,1.,0.),
        Hexagon hexagon "六角形" => polygon(6,1.,1.),
        Heptagon heptagon "七角形" => polygon(7,1.,0.),
        Octagon octagon "八角形" => polygon(8,1.,1.),
        Decagon decagon "十角形" => polygon(10,1.,1.),
        Dodecagon dodecagon "十二角形" => polygon(12,1.,1.),
        Pie pie "円グラフ" => path("M50 50H100A50 50 0 1 1 50 0Z"),
        PieWedge pieWedge "扇形" => path("M0 100A100 100 0 0 1 100 0V100Z"),
        Chord chord "弦" => path("M100 50A50 50 0 1 1 50 0Z"),
        Teardrop teardrop "涙形" => path("M100 0Q100 70 84 86A49 49 0 1 1 14 16Q30 0 100 0Z"),
        Frame frame "額縁" => path("M0 0H100V100H0Z M14 16V84H86V16Z"),
        HalfFrame halfFrame "半フレーム" => path("M0 0H100L80 20H20V80L0 100Z"),
        Corner corner "L字" => path("M0 0H32V68H100V100H0Z"),
        DiagStripe diagStripe "斜めの帯" => path("M0 66L66 0H100L0 100Z"),
        Plus plus "十字形" => path("M35 0H65V35H100V65H65V100H35V65H0V35H35Z"),
        Plaque plaque "飾り枠" => path("M0 18Q18 18 18 0H82Q82 18 100 18V82Q82 82 82 100H18Q18 82 0 82Z"),
        Can can "円柱（データベース）" => path("M0 15C0 -5 100 -5 100 15V85C100 105 0 105 0 85Z M0 15C0 35 100 35 100 15"),
        Cube cube "直方体" => path("M0 20L23 0H100V80L77 100H0Z M0 20H77L100 0 M77 20V100"),
        Bevel bevel "面取り" => path("M0 0H100V100H0Z M0 0L18 18H82L100 0 M0 100L18 82H82L100 100 M18 18V82 M82 18V82"),
        Donut donut "ドーナツ" => path("M0 50A50 50 0 1 0 100 50A50 50 0 1 0 0 50Z M23 50A27 27 0 1 0 77 50A27 27 0 1 0 23 50Z"),
        BlockArc blockArc "アーチ" => path("M0 50A50 50 0 0 1 100 50H77A27 27 0 0 0 23 50Z"),
        Arc arc "円弧" => path("M0 100A100 100 0 0 1 100 0"),
        LeftBrace leftBrace "左中かっこ" => path("M100 0Q50 0 50 12V39Q50 50 0 50Q50 50 50 61V88Q50 100 100 100"),
        RightBrace rightBrace "右中かっこ" => flip(LeftBrace.path()),
        LeftBracket leftBracket "左大かっこ" => path("M100 0H26Q0 0 0 10V90Q0 100 26 100H100"),
        RightBracket rightBracket "右大かっこ" => flip(LeftBracket.path()),
        BracePair bracePair "中かっこ" => path("M24 0Q12 0 12 12V38Q12 50 0 50Q12 50 12 62V88Q12 100 24 100 M76 0Q88 0 88 12V38Q88 50 100 50Q88 50 88 62V88Q88 100 76 100"),
        BracketPair bracketPair "大かっこ" => path("M22 0H8Q0 0 0 8V92Q0 100 8 100H22 M78 0H92Q100 0 100 8V92Q100 100 92 100H78"),
    }
    "記号とイラスト" {
        Cloud cloud "クラウド" => cloud(),
        LightningBolt lightningBolt "稲妻" => path("M52 0L3 54H40L22 100L97 30H57L79 0Z"),
        Heart heart "ハート" => path("M50 100C26 77 0 58 0 30C0 -2 33 -10 50 15C67 -10 100 -2 100 30C100 58 74 77 50 100Z"),
        Sun sun "太陽" => sun(),
        Moon moon "月" => path("M95 0C44 10 44 90 95 100C-30 113 -30 -13 95 0Z"),
        SmileyFace smileyFace "スマイル" => with_detail(ROUND,"M26 61Q50 89 74 61 M28 35A4 6 0 1 0 36 35A4 6 0 1 0 28 35 M64 35A4 6 0 1 0 72 35A4 6 0 1 0 64 35"),
        NoSmoking noSmoking "禁止" => with_detail(ROUND,"M14 14L86 86 M19 10L90 81"),
        Gear6 gear6 "歯車（6）" => gear(6),
        Gear9 gear9 "歯車（9）" => gear(9),
        Funnel funnel "じょうご" => path("M0 14C0 -5 100 -5 100 14L60 72V96Q50 104 40 96V72Z M0 14C0 32 100 32 100 14"),
        FoldedCorner foldedCorner "角折れ" => path("M0 0H100V74L75 100H0Z M75 100L72 70L100 74"),
        CornerTabs cornerTabs "コーナータブ" => path("M0 0H22L0 22Z M78 0H100V22Z M0 78L22 100H0Z M78 100L100 78V100Z"),
        PlaqueTabs plaqueTabs "飾りタブ" => path("M0 0H22A22 22 0 0 1 0 22Z M78 0H100V22A22 22 0 0 1 78 0Z M0 78A22 22 0 0 1 22 100H0Z M78 100A22 22 0 0 1 100 78V100Z"),
        SquareTabs squareTabs "四角形タブ" => path("M0 0H23V23H0Z M77 0H100V23H77Z M77 77H100V100H77Z M0 77H23V100H0Z"),
    }
    "ブロック矢印" {
        RightArrow rightArrow "右矢印" => path("M0 25H63V0L100 50L63 100V75H0Z"),
        LeftArrow leftArrow "左矢印" => flip(RightArrow.path()),
        DownArrow downArrow "下矢印" => rotate(RightArrow.path(),1),
        UpArrow upArrow "上矢印" => rotate(RightArrow.path(),-1),
        LeftRightArrow leftRightArrow "左右矢印" => path("M0 50L29 0V26H71V0L100 50L71 100V74H29V100Z"),
        UpDownArrow upDownArrow "上下矢印" => rotate(LeftRightArrow.path(),1),
        QuadArrow quadArrow "四方向矢印" => path("M50 0L74 22H60V40H78V26L100 50L78 74V60H60V78H74L50 100L26 78H40V60H22V74L0 50L22 26V40H40V22H26Z"),
        LeftRightUpArrow leftRightUpArrow "左右上矢印" => path("M50 0L75 31H61V58H79V42L100 71L79 100V83H21V100L0 71L21 42V58H39V31H25Z"),
        LeftUpArrow leftUpArrow "左上矢印" => path("M0 73L30 48V61H62V26H49L74 0L100 26H86V86H30V100Z"),
        BentArrow bentArrow "曲折矢印" => path("M0 100V55Q0 18 35 18H70V0L100 30L70 61V44H40Q25 44 25 59V100Z"),
        BentUpArrow bentUpArrow "上向き折れ矢印" => path("M0 70H58V36H42L71 0L100 36H84V100H0Z"),
        UturnArrow uturnArrow "Uターン矢印" => path("M0 100V43C0 -15 86 -15 86 43V61H100L74 94L47 61H61V43C61 16 25 16 25 43V100Z"),
        NotchedRightArrow notchedRightArrow "切り込み右矢印" => path("M0 25H64V0L100 50L64 100V75H0L14 50Z"),
        StripedRightArrow stripedRightArrow "ストライプ矢印" => path("M0 25H4V75H0Z M8 25H15V75H8Z M19 25H63V0L100 50L63 100V75H19Z"),
        HomePlate homePlate "ホームベース" => path("M0 0H72L100 50L72 100H0Z"),
        Chevron chevron "山形" => path("M0 0H72L100 50L72 100H0L28 50Z"),
        SwooshArrow swooshArrow "カーブ矢印" => path("M0 100Q20 25 70 15L66 0L100 23L75 57L72 40Q35 45 0 100Z"),
        CircularArrow circularArrow "環状矢印" => path("M90 23A46 46 0 1 0 96 66L73 62A24 24 0 1 1 70 35L56 43L100 50L100 4Z"),
        LeftCircularArrow leftCircularArrow "左環状矢印" => flip(CircularArrow.path()),
        LeftRightCircularArrow leftRightCircularArrow "双方向環状矢印" => path("M89 19A49 49 0 1 0 88 83L100 98V57H60L73 69A29 29 0 1 1 73 32L60 44H100V3Z"),
        CurvedRightArrow curvedRightArrow "右カーブ矢印" => rotate(path("M0 6C40 -11 94 16 81 67H100L69 100L38 67H54C68 30 31 13 0 28Z M0 28Q42 5 74 23"),-1),
        CurvedLeftArrow curvedLeftArrow "左カーブ矢印" => flip(CurvedRightArrow.path()),
        CurvedUpArrow curvedUpArrow "上カーブ矢印" => rotate(CurvedRightArrow.path(),-1),
        CurvedDownArrow curvedDownArrow "下カーブ矢印" => rotate(CurvedRightArrow.path(),1),
        RightArrowCallout rightArrowCallout "右矢印吹き出し" => path("M0 0H55V40H76V21L100 50L76 79V60H55V100H0Z"),
        LeftArrowCallout leftArrowCallout "左矢印吹き出し" => flip(RightArrowCallout.path()),
        UpArrowCallout upArrowCallout "上矢印吹き出し" => rotate(RightArrowCallout.path(),-1),
        DownArrowCallout downArrowCallout "下矢印吹き出し" => rotate(RightArrowCallout.path(),1),
        LeftRightArrowCallout leftRightArrowCallout "左右矢印吹き出し" => path("M25 0H75V40H85V21L100 50L85 79V60H75V100H25V60H15V79L0 50L15 21V40H25Z"),
        UpDownArrowCallout upDownArrowCallout "上下矢印吹き出し" => rotate(LeftRightArrowCallout.path(),1),
        QuadArrowCallout quadArrowCallout "四方向矢印吹き出し" => path("M50 0L65 14H56V22H78V44H86V35L100 50L86 65V56H78V78H56V86H65L50 100L35 86H44V78H22V56H14V65L0 50L14 35V44H22V22H44V14H35Z"),
    }
    "フローチャート" {
        FlowChartProcess flowChartProcess "処理" => path(BOX),
        FlowChartDecision flowChartDecision "判断" => Diamond.path(),
        FlowChartTerminator flowChartTerminator "端子（開始・終了）" => path("M23 0H77C108 0 108 100 77 100H23C-8 100 -8 0 23 0Z"),
        FlowChartInputOutput flowChartInputOutput "データ（入出力）" => Parallelogram.path(),
        FlowChartPredefinedProcess flowChartPredefinedProcess "定義済み処理" => with_detail(BOX,"M12 0V100 M88 0V100"),
        FlowChartAlternateProcess flowChartAlternateProcess "代替処理" => path("M14 0H86Q100 0 100 14V86Q100 100 86 100H14Q0 100 0 86V14Q0 0 14 0Z"),
        FlowChartInternalStorage flowChartInternalStorage "内部記憶" => with_detail(BOX,"M15 0V100 M0 18H100"),
        FlowChartDocument flowChartDocument "書類（ドキュメント）" => path("M0 0H100V76C63 52 44 117 0 88Z"),
        FlowChartMultidocument flowChartMultidocument "複数書類" => path("M0 22H81V86C52 62 31 116 0 90Z M10 22V11H90V75L81 76 M20 11V0H100V64L90 66"),
        FlowChartPreparation flowChartPreparation "準備" => path("M16 0H84L100 50L84 100H16L0 50Z"),
        FlowChartManualInput flowChartManualInput "手入力" => path("M0 25L100 0V100H0Z"),
        FlowChartManualOperation flowChartManualOperation "手作業" => rotate(Trapezoid.path(),2),
        FlowChartConnector flowChartConnector "結合子" => path(ROUND),
        FlowChartOffpageConnector flowChartOffpageConnector "他ページ結合子" => path("M0 0H100V72L50 100L0 72Z"),
        FlowChartPunchedCard flowChartPunchedCard "カード" => path("M17 0H100V100H0V19Z"),
        FlowChartPunchedTape flowChartPunchedTape "紙テープ" => path("M0 12C33 -27 67 51 100 12V88C67 127 33 49 0 88Z"),
        FlowChartSummingJunction flowChartSummingJunction "和接合子" => with_detail(ROUND,"M14.65 14.65L85.35 85.35 M85.35 14.65L14.65 85.35"),
        FlowChartOr flowChartOr "論理和" => with_detail(ROUND,"M0 50H100 M50 0V100"),
        FlowChartCollate flowChartCollate "照合" => path("M0 0H100L50 50Z M50 50L100 100H0Z"),
        FlowChartSort flowChartSort "並べ替え" => path("M50 0L100 50L50 100L0 50Z M0 50H100"),
        FlowChartExtract flowChartExtract "抜き出し" => Triangle.path(),
        FlowChartMerge flowChartMerge "組み合わせ" => rotate(Triangle.path(),2),
        FlowChartOfflineStorage flowChartOfflineStorage "オフライン記憶" => path("M0 0H100L50 100Z M36 72H64"),
        FlowChartOnlineStorage flowChartOnlineStorage "記憶データ" => path("M15 0H100C80 0 80 100 100 100H15C-5 100 -5 0 15 0Z"),
        FlowChartMagneticTape flowChartMagneticTape "磁気テープ" => path("M50 100A50 50 0 1 1 85 85H100V100Z"),
        FlowChartMagneticDisk flowChartMagneticDisk "磁気ディスク（DB）" => Can.path(),
        FlowChartMagneticDrum flowChartMagneticDrum "直接アクセス記憶" => rotate(Can.path(),1),
        FlowChartDisplay flowChartDisplay "表示（ディスプレイ）" => path("M0 50L19 0H81C106 0 106 100 81 100H19Z"),
        FlowChartDelay flowChartDelay "遅延" => path("M0 0H50A50 50 0 0 1 50 100H0Z"),
    }
    "数式記号" {
        MathPlus mathPlus "加算" => Plus.path(),
        MathMinus mathMinus "減算" => path("M0 41H100V59H0Z"),
        MathMultiply mathMultiply "乗算" => path("M0 13L13 0L50 37L87 0L100 13L63 50L100 87L87 100L50 63L13 100L0 87L37 50Z"),
        MathDivide mathDivide "除算" => path("M0 42H100V58H0Z M39 14A11 11 0 1 0 61 14A11 11 0 1 0 39 14Z M39 86A11 11 0 1 0 61 86A11 11 0 1 0 39 86Z"),
        MathEqual mathEqual "等号" => path("M0 20H100V38H0Z M0 62H100V80H0Z"),
        MathNotEqual mathNotEqual "不等号" => path("M0 20H56L65 0H80L71 20H100V38H63L52 62H100V80H44L35 100H20L29 80H0V62H37L48 38H0Z"),
    }
    "星とリボン" {
        IrregularSeal1 irregularSeal1 "爆発（1）" => path("M0 15L30 25L25 0L53 21L78 0L77 28L100 15L84 44L100 65L72 62L85 92L53 77L32 100L30 72L0 85L17 49Z"),
        IrregularSeal2 irregularSeal2 "爆発（2）" => path("M0 47L21 37L5 23L30 27L25 4L48 17L63 0L64 20L86 4L79 31L100 32L85 49L99 64L76 66L88 92L59 77L47 100L39 79L11 93L23 62L0 68L16 56Z"),
        Star4 star4 "星（4）" => polygon(4,0.34,0.),
        Star5 star5 "星（5）" => polygon(5,0.4,0.),
        Star6 star6 "星（6）" => polygon(6,0.58,0.),
        Star7 star7 "星（7）" => polygon(7,0.53,0.),
        Star8 star8 "星（8）" => polygon(8,0.64,0.),
        Star10 star10 "星（10）" => polygon(10,0.65,0.),
        Star12 star12 "星（12）" => polygon(12,0.69,0.),
        Star16 star16 "星（16）" => polygon(16,0.73,0.),
        Star24 star24 "星（24）" => polygon(24,0.76,0.),
        Star32 star32 "星（32）" => polygon(32,0.8,0.),
        Ribbon ribbon "リボン（下）" => path("M0 0H26V22H74V0H100L89 39L100 76H80V100H20V76H0L11 39Z M20 76V22H26L20 0 M80 76V22H74L80 0"),
        Ribbon2 ribbon2 "リボン（上）" => rotate(Ribbon.path(),2),
        EllipseRibbon ellipseRibbon "カーブリボン（下）" => path("M0 0L27 17V25Q50 44 73 25V17L100 0L90 33L100 63L80 78V87Q50 110 20 87V78L0 63L10 33Z M20 78V20L27 25 M80 78V20L73 25"),
        EllipseRibbon2 ellipseRibbon2 "カーブリボン（上）" => rotate(EllipseRibbon.path(),2),
        LeftRightRibbon leftRightRibbon "左右リボン" => path("M0 50L16 12V27H40V12H84V0L100 50L84 88V73H60V88H16V100Z M40 27V73H60V27H40 M40 73L60 88"),
        VerticalScroll verticalScroll "縦巻き" => path("M21 0H90C104 0 104 20 90 20H85V90Q85 100 75 100H10C-4 100 -4 80 10 80H15V10Q15 0 21 0Z M15 80H75Q85 80 85 90 M15 80V90Q15 100 10 100 M85 20V9Q85 0 90 0"),
        HorizontalScroll horizontalScroll "横巻き" => rotate(VerticalScroll.path(),1),
        Wave wave "波" => path("M0 14C34 -35 66 63 100 14V86C66 135 34 37 0 86Z"),
        DoubleWave doubleWave "二重波" => path("M0 14Q12 -10 25 14T50 14T75 14T100 14V86Q87 110 75 86T50 86T25 86T0 86Z"),
    }
    "吹き出し" {
        WedgeRectCallout wedgeRectCallout "四角形吹き出し" => path("M0 0H100V76H45L20 100L26 76H0Z"),
        WedgeRoundRectCallout wedgeRoundRectCallout "角丸吹き出し" => path("M11 0H89Q100 0 100 11V65Q100 76 89 76H45L20 100L26 76H11Q0 76 0 65V11Q0 0 11 0Z"),
        WedgeEllipseCallout wedgeEllipseCallout "楕円吹き出し" => path("M24 72C-20 51 0 0 50 0C118 0 118 80 45 80L16 100Z"),
        CloudCallout cloudCallout "雲形吹き出し" => thought(),
        BorderCallout1 borderCallout1 "線付き吹き出し（1）" => callout(1,false,true),
        BorderCallout2 borderCallout2 "線付き吹き出し（2）" => callout(2,false,true),
        BorderCallout3 borderCallout3 "線付き吹き出し（3）" => callout(3,false,true),
        AccentBorderCallout1 accentBorderCallout1 "強調線と枠（1）" => callout(1,true,true),
        AccentBorderCallout2 accentBorderCallout2 "強調線と枠（2）" => callout(2,true,true),
        AccentBorderCallout3 accentBorderCallout3 "強調線と枠（3）" => callout(3,true,true),
        Callout1 callout1 "線のみの吹き出し（1）" => callout(1,false,false),
        Callout2 callout2 "線のみの吹き出し（2）" => callout(2,false,false),
        Callout3 callout3 "線のみの吹き出し（3）" => callout(3,false,false),
        AccentCallout1 accentCallout1 "強調線付き吹き出し（1）" => callout(1,true,false),
        AccentCallout2 accentCallout2 "強調線付き吹き出し（2）" => callout(2,true,false),
        AccentCallout3 accentCallout3 "強調線付き吹き出し（3）" => callout(3,true,false),
    }
    "注釈用の線" {
        BentConnector2 bentConnector2 "カギ線" => path("M0 0H100V100"),
        BentConnector3 bentConnector3 "折れ線（3区間）" => path("M0 0H50V100H100"),
        BentConnector4 bentConnector4 "折れ線（4区間）" => path("M0 0H50V50H100V100"),
        BentConnector5 bentConnector5 "折れ線（5区間）" => path("M0 0H28V50H72V100H100"),
        CurvedConnector2 curvedConnector2 "曲線（1）" => path("M0 0Q100 0 100 100"),
        CurvedConnector3 curvedConnector3 "曲線（2）" => path("M0 0C70 0 30 100 100 100"),
        CurvedConnector4 curvedConnector4 "曲線（3）" => path("M0 0C60 0 17 50 55 50Q100 50 100 100"),
        CurvedConnector5 curvedConnector5 "曲線（4）" => path("M0 0C42 0 8 50 50 50S58 100 100 100"),
    }
    "ボタンと目印" {
        ActionButtonBlank actionButtonBlank "ボタン枠" => path(BOX),
        ActionButtonBackPrevious actionButtonBackPrevious "戻るボタン" => with_detail(BOX,"M72 18L26 50L72 82Z"),
        ActionButtonForwardNext actionButtonForwardNext "進むボタン" => flip(ActionButtonBackPrevious.path()),
        ActionButtonBeginning actionButtonBeginning "最初へボタン" => with_detail(BOX,"M77 19L33 50L77 81Z M22 19H28V81H22Z"),
        ActionButtonEnd actionButtonEnd "最後へボタン" => flip(ActionButtonBeginning.path()),
        ActionButtonHome actionButtonHome "ホームボタン" => with_detail(BOX,"M11 47L50 15L89 47H79V85H57V62H43V85H21V47Z"),
        ActionButtonHelp actionButtonHelp "ヘルプボタン" => with_detail(BOX,"M31 36C31 5 81 11 71 40C67 51 55 50 55 65H44Q42 51 55 43C75 29 44 20 43 36Z M44 74H55V85H44Z"),
        ActionButtonInformation actionButtonInformation "情報ボタン" => with_detail(BOX,"M45 18H55V30H45Z M37 38H55V72H63V82H37V72H45V48H37Z"),
        ActionButtonReturn actionButtonReturn "復帰ボタン" => with_detail(BOX,"M12 36L35 13V27H65C103 27 99 84 65 84H28V69H65C80 69 80 43 65 43H35V58Z"),
        ActionButtonMovie actionButtonMovie "動画ボタン" => with_detail(BOX,"M13 26H61V74H13Z M66 43L87 27V73L66 57Z"),
        ActionButtonDocument actionButtonDocument "文書ボタン" => with_detail(BOX,"M25 12H58L76 30V88H25Z M58 12V30H76"),
        ActionButtonSound actionButtonSound "スピーカーボタン" => with_detail(BOX,"M14 39H28L50 18V82L28 61H14Z M63 50H87 M61 36L79 22 M61 64L79 78"),
        ChartPlus chartPlus "十字の目印" => path("M50 0V100 M0 50H100"),
        ChartStar chartStar "星形の目印" => path("M50 0V100 M0 21L100 79 M0 79L100 21"),
        ChartX chartX "交差の目印" => path("M0 0L100 100 M0 100L100 0"),
    }
}
