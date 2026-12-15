param(
    [Parameter(Mandatory = $true)]
    [ValidateSet("Install", "Uninstall")]
    [string]$Action,

    [string]$PrinterName = "Reverse Print",
    [string]$PortName = "ReversePrintPort",
    [int]$PortNumber = 19100
)

$ErrorActionPreference = "Stop"

function Ensure-SpoolerRunning {
    $svc = Get-Service -Name "Spooler" -ErrorAction SilentlyContinue
    if ($svc -and $svc.Status -ne "Running") {
        Start-Service -Name "Spooler"
        $svc.WaitForStatus("Running", [TimeSpan]::FromSeconds(15))
    }
}

function Install-VirtualPrinter {
    Ensure-SpoolerRunning

    $preferredDrivers = @(
        "Microsoft Software Printer Driver",
        "Microsoft Enterprise Cloud Print Class Driver"
    )

    $installedDrivers = (Get-PrinterDriver -ErrorAction SilentlyContinue).Name
    $selectedDriver = $null

    foreach ($drv in $preferredDrivers) {
        if ($installedDrivers -contains $drv) {
            $selectedDriver = $drv
            break
        }
    }

    if (-not $selectedDriver) {
        foreach ($drv in $preferredDrivers) {
            try {
                Add-PrinterDriver -Name $drv -ErrorAction Stop
                $selectedDriver = $drv
                break
            } catch {
                Write-Warning "Driver '$drv' not available via Add-PrinterDriver: $($_.Exception.Message)"
            }
        }
    }

    if (-not $selectedDriver) {
        throw "Failed to locate or install a compatible Microsoft virtual XPS printer driver."
    }

    $existingPort = Get-PrinterPort -Name $PortName -ErrorAction SilentlyContinue
    if (-not $existingPort) {
        Add-PrinterPort -Name $PortName -PrinterHostAddress "127.0.0.1" -PortNumber $PortNumber
    }

    $existingPrinter = Get-Printer -Name $PrinterName -ErrorAction SilentlyContinue
    if (-not $existingPrinter) {
        Add-Printer -Name $PrinterName -DriverName $selectedDriver -PortName $PortName
    } else {
        if ($existingPrinter.PortName -ne $PortName -or $existingPrinter.DriverName -ne $selectedDriver) {
            Set-Printer -Name $PrinterName -DriverName $selectedDriver -PortName $PortName
        }
    }
}

function Uninstall-VirtualPrinter {
    $existingPrinter = Get-Printer -Name $PrinterName -ErrorAction SilentlyContinue
    if ($existingPrinter) {
        Get-PrintJob -PrinterName $PrinterName -ErrorAction SilentlyContinue | Remove-PrintJob -ErrorAction SilentlyContinue
        Remove-Printer -Name $PrinterName -ErrorAction SilentlyContinue
    }

    $existingPort = Get-PrinterPort -Name $PortName -ErrorAction SilentlyContinue
    if ($existingPort) {
        Remove-PrinterPort -Name $PortName -ErrorAction SilentlyContinue
    }
}

if ($Action -eq "Install") {
    Install-VirtualPrinter
} else {
    Uninstall-VirtualPrinter
}
