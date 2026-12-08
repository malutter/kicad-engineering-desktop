<#
  KED_Host.ps1  -  Bruecke zwischen den Skripten und "KiCad Engineering Desktop"

  Wird von der App vor jedem Skript geladen. Ersetzt Write-Host so, dass Text und
  Farbe ueber die Standardausgabe an die App gehen:
      <0x01>Farbe<0x02>Text[Zeilenumbruch]
  Die App zeigt den Text dann farbig im Protokollfenster an.
  Ohne die App (normales PowerShell-Fenster) wird diese Datei nicht benutzt.
#>

$env:KED_HOST = "1"
try { [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding($false) } catch {}
$OutputEncoding = New-Object System.Text.UTF8Encoding($false)
$ProgressPreference = "SilentlyContinue"

function global:Write-Host {
    [CmdletBinding()]
    param(
        [Parameter(Position = 0, ValueFromPipeline = $true, ValueFromRemainingArguments = $true)][object]$Object,
        [switch]$NoNewline,
        [object]$Separator = " ",
        [System.ConsoleColor]$ForegroundColor,
        [System.ConsoleColor]$BackgroundColor
    )
    process {
        $parts = New-Object System.Collections.Generic.List[string]
        foreach ($o in @($Object)) {
            if ($null -eq $o) { continue }
            if (($o -is [System.Collections.IEnumerable]) -and -not ($o -is [string])) {
                foreach ($i in $o) { $parts.Add([string]$i) }
            } else { $parts.Add([string]$o) }
        }
        $text = [string]::Join([string]$Separator, $parts.ToArray())
        $c = ""
        if ($PSBoundParameters.ContainsKey("ForegroundColor")) { $c = [string]$ForegroundColor }
        $s = [string][char]1 + $c + [string][char]2 + $text
        if (-not $NoNewline) { $s += "`n" }
        [Console]::Out.Write($s)
        [Console]::Out.Flush()
    }
}
