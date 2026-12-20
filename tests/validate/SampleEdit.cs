// Independent editing exercise for the two synthetic acceptance workbooks.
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
        var id = part.Workbook.Descendants<Sheet>().First().Id.Value;
        return ((WorksheetPart)part.GetPartById(id)).DrawingsPart.WorksheetDrawing;
    }

    public static void Run(string source, string target)
    {
        File.Copy(source, target, overwrite: false);
        string groupName;
        string movedColumn;
        using (var book = SpreadsheetDocument.Open(target, true)) {
            var drawing = Drawing(book);
            var groups = drawing.Descendants<X.GroupShape>();
            var device = groups.Last(g => g.Elements<X.Shape>().Any(s => Name(s).StartsWith("ポート名 ")));
            groupName = Name(device);
            var port = device.Elements<X.Shape>().First(s => Name(s).StartsWith("ポート名 "));
            var label = device.Elements<X.Shape>().Last(s => s.Descendants<A.Text>().Any());
            if (label == port) throw new InvalidDataException("Missing equipment name");
            label.Descendants<A.Text>().First().Text = "機器変更";
            port.Descendants<A.Text>().Single().Text = "試験01";
            var legend = groups.Single(g => Name(g).StartsWith("凡例 "));
            legend.Descendants<A.Text>().First().Text = "凡例変更";

            // Move the device and its children exactly one column as a group.
            var anchor = (X.TwoCellAnchor)device.Parent;
            foreach (var column in anchor.Descendants<X.ColumnId>())
                column.Text = (int.Parse(column.Text) + 1).ToString();
            movedColumn = anchor.FromMarker.ColumnId.Text;
            var offset = device.Descendants<A.TransformGroup>().Single().GetFirstChild<A.Offset>();
            offset.X = offset.X.Value + 228600L;
            drawing.Save();
        }
        using var check = SpreadsheetDocument.Open(target, false);
        var root = Drawing(check);
        var changed = root.Descendants<X.GroupShape>().Single(g => Name(g) == groupName);
        var labels = changed.Descendants<A.Text>().Select(t => t.Text).ToArray();
        if (!labels.Contains("機器変更") || !labels.Contains("試験01") ||
            ((X.TwoCellAnchor)changed.Parent).FromMarker.ColumnId.Text != movedColumn ||
            !root.Descendants<A.Text>().Any(t => t.Text == "凡例変更"))
            throw new InvalidDataException("The edited group or legend was not preserved");
        Console.WriteLine($"Open XML SDK moved {groupName} and edited device, port and legend text.");
    }
}
