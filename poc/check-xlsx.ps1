param(
    [Parameter(Mandatory)][string] $Workbook,
    [int] $Sheets = 2,
    [int] $MinimumGroups = 2,
    [switch] $CellsOnly
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem
$zip = [System.IO.Compression.ZipFile]::OpenRead((Resolve-Path -LiteralPath $Workbook).Path)
try {
    $parts = @{}
    foreach ($entry in $zip.Entries) {
        $stream = $entry.Open()
        try {
            $doc = New-Object System.Xml.XmlDocument
            $doc.XmlResolver = $null
            $doc.Load($stream)
            $parts.Add($entry.FullName, $doc)
        } finally {
            $stream.Dispose()
        }
    }
    foreach ($file in '[Content_Types].xml','_rels/.rels','xl/workbook.xml','xl/styles.xml','xl/_rels/workbook.xml.rels') {
        if (!$parts.ContainsKey($file)) { throw "Missing part $file" }
    }
    $sheetsFound = @($parts['xl/workbook.xml'].SelectNodes("//*[local-name()='sheet']")).Count
    if ($sheetsFound -ne $Sheets) { throw "Expected $Sheets sheets, got $sheetsFound" }
    $groupCount = 0
    $connectorCount = 0
    $formulaLikeStrings = 0
    $mergedCount = 0
    foreach ($file in $parts.Keys) {
        if ($file -like '*.rels') {
            $base = $file -replace '_rels/[^/]+$', ''
            foreach ($relationship in $parts[$file].DocumentElement.ChildNodes) {
                if ($relationship.TargetMode -eq 'External') { throw 'External relationship' }
                $uri = [uri]::new([uri]("https://package.invalid/" + $base), $relationship.Target)
                if (!$parts.ContainsKey($uri.AbsolutePath.TrimStart('/'))) { throw "Broken relationship $file" }
            }
        }
        if ($file -match '^xl/worksheets/sheet[0-9]+\.xml$') {
            $formulaLikeStrings += @($parts[$file].SelectNodes("//*[local-name()='c' and @t='inlineStr'][starts-with(., '=')]")).Count
            $mergedCount += @($parts[$file].SelectNodes("//*[local-name()='mergeCell']")).Count
            if ($parts[$file].SelectSingleNode("//*[local-name()='f']")) { throw 'Formula in user text' }
        }
        if ($file -match '^xl/drawings/drawing[0-9]+\.xml$') {
            $doc = $parts[$file]
            $groupCount += @($doc.SelectNodes("//*[local-name()='grpSp']")).Count
            $connectorCount += @($doc.SelectNodes("//*[local-name()='cxnSp']")).Count
            $ids = @{}
            foreach ($item in $doc.SelectNodes("//*[local-name()='cNvPr']")) { $ids.Add($item.id, $true) }
            foreach ($item in $doc.SelectNodes("//*[local-name()='stCxn' or local-name()='endCxn']")) {
                if (!$ids.ContainsKey($item.id)) { throw 'Broken connector target' }
            }
            if ($doc.SelectSingleNode("//*[local-name()='pic']")) { throw 'Unexpected picture' }
        }
    }
    if ($mergedCount -lt 1) { throw 'Missing merged cell' }
    if ($Sheets -eq 2 -and $formulaLikeStrings -ne 1) { throw 'Formula-like text was not preserved' }
    if ($CellsOnly) {
        if ($groupCount -or $connectorCount) { throw 'Unexpected drawings in control workbook' }
    } elseif ($groupCount -lt $MinimumGroups -or $connectorCount -eq 0) {
        throw 'Missing native DrawingML groups or connectors'
    }
    "Sheets=$sheetsFound Merged=$mergedCount Groups=$groupCount Connectors=$connectorCount InlineFormulaLike=$formulaLikeStrings"
} finally {
    $zip.Dispose()
}
