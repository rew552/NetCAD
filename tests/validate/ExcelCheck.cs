// Optional, interactive Windows test. NetCAD itself never uses COM.
// Generate a fresh workbook with a trusted local CLI. Never open a supplied
// workbook, suppress repair dialogs, or modify an existing Excel session.
using System.Diagnostics;
using System.Runtime.Versioning;
using DocumentFormat.OpenXml;
using DocumentFormat.OpenXml.Packaging;
using DocumentFormat.OpenXml.Spreadsheet;
using DocumentFormat.OpenXml.Validation;
using X = DocumentFormat.OpenXml.Drawing.Spreadsheet;

static class ExcelCheck
{
    static void Generate(string cli, params string[] args)
    {
        var start = new ProcessStartInfo(cli) { UseShellExecute = false };
        foreach (var arg in args) start.ArgumentList.Add(arg);
        using var proc = Process.Start(start);
        proc.WaitForExit();
        if (proc.ExitCode != 0) throw new InvalidDataException($"CLI returned {proc.ExitCode}");
    }

    static string Name(OpenXmlElement item) =>
        item.Descendants<X.NonVisualDrawingProperties>().First().Name.Value;

    record Items(string Device, string Label, string Port, string Border,
                 string Legend, string Title, string Wire);

    // Locate the actual element names before opening Excel. IDs can change as
    // drawing elements are added to the fixture.
    static Items Preflight(string path)
    {
        using var book = SpreadsheetDocument.Open(path, false);
        var problem = new OpenXmlValidator().Validate(book).FirstOrDefault();
        if (problem != null) throw new InvalidDataException(problem.Description);
        var part = book.WorkbookPart;
        var sheets = part.Workbook.Descendants<Sheet>().ToArray();
        if (sheets.Length != 3) throw new InvalidDataException("Expected three worksheets");
        var drawing = ((WorksheetPart)part.GetPartById(sheets[0].Id.Value)).DrawingsPart.WorksheetDrawing;
        var groups = drawing.Descendants<X.GroupShape>();
        var device = groups.Single(g => Name(g).StartsWith("WEB-01 "));
        var legend = groups.Single(g => Name(g).StartsWith("凡例 "));
        var wire = drawing.Elements<X.TwoCellAnchor>().SelectMany(a => a.Elements<X.ConnectionShape>())
            .First(s => Name(s).StartsWith("配線 "));
        string Child(X.GroupShape parent, string name) => parent.ChildElements
            .Where(s => s is X.Shape or X.ConnectionShape).Select(Name)
            .FirstOrDefault(n => n.StartsWith(name + " "))
            ?? throw new InvalidDataException($"Missing {name} in {Name(parent)}");
        return new Items(Name(device), Child(device, "WEB-01"), Child(device, "ポート名"),
            Child(device, "ポート境界"), Name(legend), Child(legend, "凡例"), Name(wire));
    }

    public static int Run(string cli)
    {
        var dir = Directory.CreateTempSubdirectory("NetCAD-Excel-").FullName;
        Console.WriteLine($"Test directory: {dir}");
        var file = Path.Combine(dir, "検証用 図面.ncad");
        var source = Path.Combine(dir, "出力.xlsx");
        Generate(cli, "sample", file);
        Generate(cli, "export", file, source);
        var items = Preflight(source);
        Console.WriteLine($"Preflight passed: {items}");
        if (!OperatingSystem.IsWindows()) {
            Console.Error.WriteLine("NOT RUN: Windows and desktop Excel are required for the edit test.");
            return 2;
        }
        return Edit(source, Path.Combine(dir, "再保存.xlsx"), items);
    }

    static void Check(bool ok, string message)
    {
        if (!ok) throw new InvalidDataException(message);
    }

    [SupportedOSPlatform("windows")]
    static int Edit(string source, string output, Items items)
    {
        var type = Type.GetTypeFromProgID("Excel.Application");
        if (type == null) {
            Console.Error.WriteLine("NOT RUN: Desktop Excel is unavailable.");
            return 2;
        }
        dynamic app = Activator.CreateInstance(type);
        Check(!app.Visible && app.Workbooks.Count == 0, "No isolated Excel instance");
        dynamic book = null;
        int security = app.AutomationSecurity;
        try {
            app.AutomationSecurity = 3; // msoAutomationSecurityForceDisable
            app.Visible = true;
            app.DisplayAlerts = true;
            Console.WriteLine($"Excel {app.Version}, build {app.Build}. Check for repair dialogs.");
            double left = 0;
            for (int i = 0; i < 2; i++) {
                // UpdateLinks=0, normal loading. Retain native Excel warnings.
                book = app.Workbooks.Open(i == 0 ? source : output, 0, false);
                Check(book.Worksheets.Count == 3, "Sheet count");
                dynamic sheet = book.Worksheets.Item(1);
                dynamic group = sheet.Shapes.Item(items.Device);
                dynamic legend = sheet.Shapes.Item(items.Legend);
                dynamic wire = sheet.Shapes.Item(items.Wire);
                Check(group.Type == 6 && legend.Type == 6, "Equipment and legend must be groups");
                Check(wire.Connector == -1, "Expected an editable connector");
                dynamic label = group.GroupItems.Item(items.Label).TextFrame2.TextRange;
                dynamic port = group.GroupItems.Item(items.Port).TextFrame2.TextRange;
                dynamic border = group.GroupItems.Item(items.Border);
                dynamic title = legend.GroupItems.Item(items.Title).TextFrame2.TextRange;
                dynamic cell = sheet.Range["A50"];
                const int red = 0x0000FF; // Office RGB
                if (i == 0) {
                    Check(label.Text == "WEB-01" && port.Text == "GE1", "Original equipment labels");
                    left = (double)group.Left + (double)sheet.Range["A1"].Width;
                    group.Left = (float)left;
                    label.Text = "WEB-検証";
                    port.Text = "試験01";
                    border.Line.ForeColor.RGB = red;
                    title.Text = "凡例変更";
                    wire.Line.ForeColor.RGB = red;
                    cell.Value2 = "確認済";
                    book.SaveCopyAs(output);
                } else {
                    Check(Math.Abs((double)group.Left - left) < 0.75, "Moved group");
                    Check(label.Text == "WEB-検証" && port.Text == "試験01", "Edited equipment labels");
                    Check(border.Line.ForeColor.RGB == red, "Port border");
                    Check(title.Text == "凡例変更", "Legend text");
                    Check(wire.Line.ForeColor.RGB == red, "Wire color");
                    Check(cell.Value2 == "確認済", "Cell text");
                }
                book.Close(false);
                book = null;
            }
            Console.WriteLine("Excel edits survived reopening. Inspect layout and warnings separately.");
            return 0;
        } finally {
            try {
                if (book != null) book.Close(false);
            } finally {
                app.AutomationSecurity = security;
                // Never quit a session containing anything else the user opened.
                if (app.Workbooks.Count == 0) app.Quit();
            }
        }
    }
}
