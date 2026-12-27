# Literal paths in the initial PowerShell session. The host checks every request
# independently, including requests sent without these functions.
$script:KuruLocation = $env:KURU_WORKSPACE
$script:KuruUtf8 = [Text.UTF8Encoding]::new($false, $true)

function Invoke-KuruFile([byte]$Op, [string]$Path, [string]$Text = '', [switch]$Probe) {
    $ErrorActionPreference = 'Stop'
    if (!$Path -or ([IO.Path]::IsPathRooted($Path) -and $Path -notmatch '^[a-z]:[\\/]')) {
        throw 'Expected a literal relative path or an absolute drive path.'
    }
    # .NET Framework may trim these before the host can check the spelling.
    foreach ($part in ($Path -split '[\\/]')) {
        if ($part -notin '.', '..' -and $part -match '[. ]$') {
            throw 'A literal path component cannot end with a space or period.'
        }
    }
    $full = [IO.Path]::GetFullPath([IO.Path]::Combine($script:KuruLocation, $Path))
    if ($script:KuruUtf8.GetByteCount($full) -gt 32768 -or $script:KuruUtf8.GetByteCount($Text) -gt 1MB) {
        throw 'File request exceeds the supported size.'
    }
    $name = $script:KuruUtf8.GetBytes($full)
    $data = $script:KuruUtf8.GetBytes($Text)
    $script:KuruWriter.Write($Op)
    $script:KuruWriter.Write([uint32]$name.Length)
    $script:KuruWriter.Write($name)
    $script:KuruWriter.Write([uint32]$data.Length)
    $script:KuruWriter.Write($data)
    $script:KuruWriter.Flush()

    $status = $script:KuruReader.ReadByte()
    $length = $script:KuruReader.ReadUInt32()
    if ($length -gt 1MB) { throw 'Oversized file response.' }
    $bytes = $script:KuruReader.ReadBytes([int]$length)
    if ($bytes.Length -ne $length) { throw 'Incomplete file response.' }
    if ($status -eq 0 -or $status -eq 2) {
        if ($Probe) { return }
        if ($status -eq 2) { throw 'File or directory not found.' }
        throw 'Access is denied.'
    }
    if ($status -ne 1) { throw 'Invalid file response.' }
    if ($Op -eq 3) { return ,$bytes }
    if ($Op -le 2) {
        Microsoft.PowerShell.Utility\ConvertFrom-Json -InputObject $script:KuruUtf8.GetString($bytes)
    }
}

function Get-Content {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory, Position=0)][Alias('LiteralPath')][string]$Path,
        [switch]$Raw, [ValidateSet('UTF8')][string]$Encoding
    )
    $ErrorActionPreference = 'Stop'
    $bytes = Invoke-KuruFile 3 $Path
    $text = $script:KuruUtf8.GetString($bytes)
    if ($text.Length -and $text[0] -eq [char]0xFEFF) { $text = $text.Substring(1) }
    if ($Raw) { return $text }
    $lines = [IO.StringReader]::new($text)
    while ($null -ne ($line = $lines.ReadLine())) { $line }
}

# Collect a text pipeline into one bounded write. The frame limit also applies
# to the encoded byte count, which can exceed the character count.
function Add-KuruText($Buffer, [string[]]$Values, [bool]$NoNewline) {
    foreach ($line in $Values) {
        if ($line.Length + $Buffer.Length -gt 1MB) { throw 'File content exceeds 1 MiB.' }
        [void]$Buffer.Append($line)
        if (!$NoNewline) { [void]$Buffer.AppendLine() }
    }
}

function Set-Content {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory, Position=0)][Alias('LiteralPath')][string]$Path,
        [Parameter(Mandatory, Position=1, ValueFromPipeline)][AllowEmptyString()][string[]]$Value,
        [switch]$NoNewline, [ValidateSet('UTF8')][string]$Encoding
    )
    begin { $body = $null }
    process {
        if ($null -eq $body) { $body = [Text.StringBuilder]::new() }
        Add-KuruText $body $Value $NoNewline
    }
    end { if ($null -ne $body) { Invoke-KuruFile 4 $Path $body.ToString() } }
}

function Add-Content {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory, Position=0)][Alias('LiteralPath')][string]$Path,
        [Parameter(Mandatory, Position=1, ValueFromPipeline)][AllowEmptyString()][string[]]$Value,
        [switch]$NoNewline, [ValidateSet('UTF8')][string]$Encoding
    )
    begin { $body = $null }
    process {
        if ($null -eq $body) { $body = [Text.StringBuilder]::new() }
        Add-KuruText $body $Value $NoNewline
    }
    end { if ($null -ne $body) { Invoke-KuruFile 5 $Path $body.ToString() } }
}

function Out-File {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory, Position=0)][Alias('LiteralPath')][string]$FilePath,
        [Parameter(ValueFromPipeline)]$InputObject,
        [switch]$Append, [switch]$NoNewline, [ValidateSet('UTF8')][string]$Encoding
    )
    # Windows PowerShell can skip the end block for expression redirection.
    # Open even for an empty pipeline, then append each record as it arrives.
    begin {
        $op = if ($Append) { 5 } else { 4 }
        Invoke-KuruFile $op $FilePath
        $size = 0
    }
    process {
        $body = [Text.StringBuilder]::new()
        if ($InputObject -is [string]) {
            Add-KuruText $body $InputObject $NoNewline
        } else {
            Microsoft.PowerShell.Utility\Out-String -Stream -InputObject $InputObject -ErrorAction Stop |
                ForEach-Object { Add-KuruText $body $_ $NoNewline }
        }
        $text = $body.ToString()
        $size += $script:KuruUtf8.GetByteCount($text)
        if ($size -gt 1MB) { throw 'File content exceeds 1 MiB.' }
        Invoke-KuruFile 5 $FilePath $text
    }
}

function Test-Path {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory, Position=0)][Alias('LiteralPath')][string]$Path,
        [ValidateSet('Any','Leaf','Container')][string]$PathType = 'Any'
    )
    $item = Invoke-KuruFile 1 $Path -Probe
    if ($null -eq $item) { return $false }
    return $PathType -eq 'Any' -or $item.PSIsContainer -eq ($PathType -eq 'Container')
}

function Get-ChildItem {
    [CmdletBinding()]
    param([Alias('LiteralPath')][string]$Path = '.', [switch]$Name)
    foreach ($item in (Invoke-KuruFile 2 $Path)) {
        if ($Name) { $item.Name } else { $item }
    }
}

function Get-Item {
    [CmdletBinding()]
    param([Parameter(Mandatory)][Alias('LiteralPath')][string]$Path)
    Invoke-KuruFile 1 $Path
}

function New-Item {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory, Position=0)][Alias('LiteralPath')][string]$Path,
        [Alias('Type')][ValidateSet('File','Directory')][string]$ItemType = 'File',
        [string]$Value = ''
    )
    if ($ItemType -eq 'Directory') {
        if ($PSBoundParameters.ContainsKey('Value')) { throw 'Directories cannot have a value.' }
        Invoke-KuruFile 7 $Path
    } else {
        Invoke-KuruFile 6 $Path $Value
    }
    Get-Item -LiteralPath $Path
}

function Remove-Item {
    [CmdletBinding()]
    param([Parameter(Mandatory)][Alias('LiteralPath')][string]$Path)
    Invoke-KuruFile 8 $Path
}

function Get-Location {
    [CmdletBinding()]
    param()
    $script:KuruLocation |
        Microsoft.PowerShell.Utility\Add-Member -NotePropertyMembers @{ Path = $script:KuruLocation } -PassThru -Force
}

function Set-Location {
    [CmdletBinding()]
    param([Parameter(Mandatory)][Alias('LiteralPath')][string]$Path, [switch]$PassThru)
    $item = Get-Item -LiteralPath $Path
    if (!$item.PSIsContainer) { throw 'Expected a directory.' }
    $script:KuruLocation = $item.FullName
    $script:PWD = Get-Location
    if ($PassThru) { $script:PWD }
}

$script:PWD = Get-Location
