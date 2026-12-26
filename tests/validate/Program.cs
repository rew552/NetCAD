// Optional independent OOXML schema check. Never needed to run NetCAD.
using DocumentFormat.OpenXml.Packaging;
using DocumentFormat.OpenXml.Validation;
if (args.Length == 0) return 2;
if (args is ["--excel-sample" or "--excel-infrastructure", var cli]) {
    try {
        return ExcelCheck.Run(Path.GetFullPath(cli), args[0] == "--excel-infrastructure");
    } catch (Exception error) {
        Console.Error.WriteLine($"Excel check failed: {error.Message}");
        return 1;
    }
}
if (args is ["--edit-sample", var source, var target]) {
    SampleEdit.Run(source, target);
    args = [target];
}
var errors = 0;
foreach (var filename in args) {
    using var book = SpreadsheetDocument.Open(filename, false);
    var before = errors;
    foreach (var problem in new OpenXmlValidator().Validate(book)) {
        if (errors++ - before < 24)
            Console.Error.WriteLine($"{problem.Part?.Uri} {problem.Path?.XPath} {problem.Description}");
    }
    Console.WriteLine($"{filename}  {errors-before} validation errors");
}
return errors == 0 ? 0 : 1;
