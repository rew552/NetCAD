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

    record Items(string Sheet, int SheetCount, string Device, string Label, string Port, string Border,
                 string Legend, string Title, string Wire, string WireLabel, string Card, string CardLabel);

    // Locate the actual element names before opening Excel. IDs can change as
    // drawing elements are added to the fixture.
    static Items Preflight(string path, bool infrastructure)
    {
        using var book = SpreadsheetDocument.Open(path, false);
        var problem = new OpenXmlValidator().Validate(book).FirstOrDefault();
        if (problem != null) throw new InvalidDataException(problem.Description);
        var part = book.WorkbookPart;
        var sheets = part.Workbook.Descendants<Sheet>().ToArray();
        var sheet = sheets.Single(s => s.Name.Value == (infrastructure ? "増設・分岐" : "物理構成"));
        var drawing = ((WorksheetPart)part.GetPartById(sheet.Id.Value)).DrawingsPart.WorksheetDrawing;
        var groups = drawing.Descendants<X.GroupShape>();
        string deviceName = infrastructure ? "Modular SW-01" : "WEB-01";
        var device = groups.Single(g => Name(g).StartsWith(deviceName + " "));
        var ports = infrastructure ? device.Elements<X.GroupShape>().Single(g => Name(g).StartsWith("Slot 1 ")) : device;
        if (infrastructure) {
            Check(device.Elements<X.GroupShape>().Count() == 2, "Expected two nested card groups");
            Check(ports.Elements<X.Shape>().Count(s => Name(s).StartsWith("ポート名 ")) == 8, "Card ports");
            var access = groups.Single(g => Name(g).StartsWith("Access SW-01 "));
            Check(access.Elements<X.Shape>().Count(s => Name(s).StartsWith("ポート名 ")) == 48, "Access ports");
        }
        var legend = groups.Single(g => Name(g).StartsWith("凡例 "));
        var wire = drawing.Elements<X.TwoCellAnchor>().SelectMany(a => a.Elements<X.ConnectionShape>())
            .First(s => Name(s).StartsWith("配線 "));
        var wireLabel = drawing.Elements<X.TwoCellAnchor>().SelectMany(a => a.Elements<X.Shape>())
            .First(s => Name(s).StartsWith("配線ラベル "));
        string Child(X.GroupShape parent, string name) => parent.ChildElements
            .Where(s => s is X.Shape or X.ConnectionShape).Select(Name)
            .FirstOrDefault(n => n.StartsWith(name + " "))
            ?? throw new InvalidDataException($"Missing {name} in {Name(parent)}");
        return new Items(sheet.Name.Value, sheets.Length, Name(device), Child(device, deviceName), Child(ports, "ポート名"),
            Child(ports, "ポート境界"), Name(legend), Child(legend, "凡例"), Name(wire), Name(wireLabel),
            infrastructure ? Name(ports) : null, infrastructure ? Child(ports, "Slot 1") : null);
    }

    public static int Run(string cli, bool infrastructure)
    {
        var dir = Directory.CreateTempSubdirectory("NetCAD-Excel-").FullName;
        Console.WriteLine($"Test directory: {dir}");
        var file = Path.Combine(dir, "検証用 図面.ncad");
        var source = Path.Combine(dir, "出力.xlsx");
        if (infrastructure) Generate(cli, "sample", file, "--infrastructure");
        else Generate(cli, "sample", file);
        Generate(cli, "export", file, source);
        var items = Preflight(source, infrastructure);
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
            bool nested = items.Card != null;
            for (int i = 0; i < 2; i++) {
                // UpdateLinks=0, normal loading. Retain native Excel warnings.
                book = app.Workbooks.Open(i == 0 ? source : output, 0, false);
                Check(book.Worksheets.Count == items.SheetCount, "Sheet count");
                dynamic sheet = book.Worksheets.Item(items.Sheet);
                dynamic group = sheet.Shapes.Item(items.Device);
                dynamic legend = sheet.Shapes.Item(items.Legend);
                dynamic wire = sheet.Shapes.Item(items.Wire);
                dynamic wireLabel = sheet.Shapes.Item(items.WireLabel).TextFrame2.TextRange;
                Check(group.Type == 6 && legend.Type == 6, "Equipment and legend must be groups");
                Check(wire.Connector == -1, "Expected an editable connector");
                dynamic label = group.GroupItems.Item(items.Label).TextFrame2.TextRange;
                dynamic ports = nested ? group.GroupItems.Item(items.Card) : group;
                dynamic card = nested ? ports.GroupItems.Item(items.CardLabel).TextFrame2.TextRange : null;
                dynamic port = ports.GroupItems.Item(items.Port).TextFrame2.TextRange;
                dynamic border = ports.GroupItems.Item(items.Border);
                dynamic title = legend.GroupItems.Item(items.Title).TextFrame2.TextRange;
                dynamic cell = sheet.Range["A50"];
                const int red = 0x0000FF; // Office RGB
                if (i == 0) {
                    Check(label.Text == (nested ? "Modular SW-01" : "WEB-01") && port.Text == (nested ? "1" : "GE1"), "Original equipment labels");
                    if (nested) {
                        Check(ports.Type == 6 && card.Text == "Slot 1", "Nested card");
                        card.Text = "増設01";
                    }
                    left = (double)group.Left + (double)sheet.Range["A1"].Width;
                    group.Left = (float)left;
                    label.Text = "機器変更";
                    port.Text = "試験01";
                    border.Line.ForeColor.RGB = red;
                    title.Text = "凡例変更";
                    wire.Line.ForeColor.RGB = red;
                    wireLabel.Text = "配線確認";
                    cell.Value2 = "確認済";
                    book.SaveCopyAs(output);
                } else {
                    Check(Math.Abs((double)group.Left - left) < 0.75, "Moved group");
                    Check(label.Text == "機器変更" && port.Text == "試験01", "Edited equipment labels");
                    if (nested) Check(card.Text == "増設01", "Edited nested card");
                    Check(border.Line.ForeColor.RGB == red, "Port border");
                    Check(title.Text == "凡例変更", "Legend text");
                    Check(wire.Line.ForeColor.RGB == red, "Wire color");
                    Check(wireLabel.Text == "配線確認", "Wire label");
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
