// Independent editing exercise for the synthetic acceptance workbooks.
// The source is never opened for writing and the output may not exist.
using DocumentFormat.OpenXml;
using DocumentFormat.OpenXml.Packaging;
using DocumentFormat.OpenXml.Spreadsheet;
using A = DocumentFormat.OpenXml.Drawing;
using X = DocumentFormat.OpenXml.Drawing.Spreadsheet;

static class SampleEdit
{
    static string Name(OpenXmlElement item) =>
        item.Descendants<X.NonVisualDrawingProperties>().First().Name.Value;

    static X.WorksheetDrawing Drawing(SpreadsheetDocument book)
    {
        var part = book.WorkbookPart;
        var sheets = part.Workbook.Descendants<Sheet>().ToArray();
        var id = (sheets.SingleOrDefault(s => s.Name.Value == "増設・分岐") ?? sheets.First()).Id.Value;
        return ((WorksheetPart)part.GetPartById(id)).DrawingsPart.WorksheetDrawing;
    }

    public static void Run(string source, string target)
    {
        File.Copy(source, target, overwrite: false);
        string groupName;
        string movedColumn;
        bool nested;
        bool icons;
        string wireLabel = null;
        using (var book = SpreadsheetDocument.Open(target, true)) {
            var drawing = Drawing(book);
            var groups = drawing.Descendants<X.GroupShape>();
            var assembly = groups.SingleOrDefault(g => Name(g).StartsWith("Modular SW-01 "));
            nested = assembly != null;
            icons = book.WorkbookPart.Workbook.Descendants<Sheet>().Any(s => s.Name.Value == "標準アイコン");
            var device = icons ? groups.Single(g => Name(g).StartsWith("無線制御（WLC） "))
                : assembly ?? groups.Last(g => g.Elements<X.Shape>().Any(s => Name(s).StartsWith("ポート名 ")));
            groupName = Name(device);
            var ports = device;
            if (nested) {
                var text = drawing.Elements<X.TwoCellAnchor>().SelectMany(a => a.Elements<X.Shape>())
                    .First(s => Name(s).StartsWith("配線ラベル "));
                wireLabel = Name(text);
                text.Descendants<A.Text>().First().Text = "配線確認";
                ports = device.Elements<X.GroupShape>().Single(s => Name(s).StartsWith("Slot 1 "));
                ports.Elements<X.Shape>().Single(s => Name(s).StartsWith("Slot 1 ")).Descendants<A.Text>().Single().Text = "増設01";
            }
            var label = device.Elements<X.Shape>().Last(s => s.Descendants<A.Text>().Any());
            label.Descendants<A.Text>().First().Text = icons ? "無線制御 02" : "機器変更";
            if (!icons) {
                var port = ports.Elements<X.Shape>().First(s => Name(s).StartsWith("ポート名 "));
                if (label == port) throw new InvalidDataException("Missing equipment name");
                port.Descendants<A.Text>().Single().Text = "試験01";
                var legend = groups.Single(g => Name(g).StartsWith("凡例 "));
                legend.Descendants<A.Text>().First().Text = "凡例変更";
            }

            // Move the device and its children exactly one column as a group.
            var anchor = (X.TwoCellAnchor)device.Parent;
            foreach (var column in anchor.Descendants<X.ColumnId>())
                column.Text = (int.Parse(column.Text) + 1).ToString();
            movedColumn = anchor.FromMarker.ColumnId.Text;
            var offset = device.GetFirstChild<X.GroupShapeProperties>().GetFirstChild<A.TransformGroup>().GetFirstChild<A.Offset>();
            offset.X = offset.X.Value + 228600L;
            drawing.Save();
        }
        using var check = SpreadsheetDocument.Open(target, false);
        var root = Drawing(check);
        var changed = root.Descendants<X.GroupShape>().Single(g => Name(g) == groupName);
        var labels = changed.Descendants<A.Text>().Select(t => t.Text).ToArray();
        if (((X.TwoCellAnchor)changed.Parent).FromMarker.ColumnId.Text != movedColumn)
            throw new InvalidDataException("The edited group did not move");
        if (icons) {
            if (labels.Single() != "無線制御 02" || !changed.Descendants<A.CustomGeometry>().Any() ||
                changed.Descendants<X.ConnectionShape>().Any() || changed.Descendants<X.Picture>().Any())
                throw new InvalidDataException("Icon geometry or editable name lost");
            Console.WriteLine($"Open XML SDK moved {groupName} and edited its label.");
            return;
        }
        if (!labels.Contains("機器変更") || !labels.Contains("試験01") ||
            !root.Descendants<A.Text>().Any(t => t.Text == "凡例変更"))
            throw new InvalidDataException("The edited group or legend was not preserved");
        if (nested) {
            var wire = root.Elements<X.TwoCellAnchor>().SelectMany(a => a.Elements<X.Shape>()).Single(s => Name(s) == wireLabel);
            if (wire.Descendants<A.Text>().First().Text != "配線確認")
                throw new InvalidDataException("Editable wire label lost");
            var cards = changed.Elements<X.GroupShape>().ToArray();
            if (cards.Length != 2 || !cards[0].Descendants<A.Text>().Any(t => t.Text == "増設01") ||
                !cards[0].Descendants<A.Text>().Any(t => t.Text == "試験01") ||
                !cards[1].Descendants<A.Text>().Any(t => t.Text == "Slot 2"))
                throw new InvalidDataException("Nested card and sibling edits");
            Console.WriteLine("Nested card, port and wire label edits preserved. Sibling unchanged.");
        }
        Console.WriteLine($"Open XML SDK moved {groupName} and edited device, port and legend text.");
    }
}
