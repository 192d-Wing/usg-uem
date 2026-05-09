<#
.SYNOPSIS
    Drives the USG-UEM dev MVP loop end-to-end against a local api-server.

.DESCRIPTION
    Mints an enrollment token, enrolls a fake device, checks in (twice — once
    bare, once after assigning an application), publishes the assignment, and
    posts a final status report. Confirms M2's "boots end-to-end" milestone.

    Prereqs: api-server running at http://127.0.0.1:8080 with APP_ENV=development
    and the seed migration applied. The dev admin email and Windows enrollment
    profile id come from migrations/0003_seed.sql.

    Run with: powershell -ExecutionPolicy Bypass -File scripts/dev-seed-app.ps1
    (the bypass is needed if the system's default execution policy is Restricted).

.PARAMETER ApiBaseUrl
    Override the api-server base URL.

.PARAMETER AdminEmail
    Email of the seeded dev admin.

.PARAMETER ProfileId
    Windows enrollment profile UUID from the seed migration.
#>

[CmdletBinding()]
param(
    [string]$ApiBaseUrl = 'http://127.0.0.1:8080',
    [string]$AdminEmail = 'admin@local',
    [string]$ProfileId  = '00000000-0000-0000-0000-0000000000c1'
)

$ErrorActionPreference = 'Stop'

$adm = @{
    'X-Dev-Admin-Email' = $AdminEmail
    'Content-Type'      = 'application/json'
}

function New-Nonce {
    $bytes = [byte[]]::new(32)
    [System.Security.Cryptography.RandomNumberGenerator]::Fill($bytes)
    [Convert]::ToBase64String($bytes)
}

function Now-Iso { (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ') }

Write-Host '--- 1. Mint enrollment token ---' -ForegroundColor Cyan
$tok = Invoke-RestMethod -Method Post -Uri "$ApiBaseUrl/api/v1/admin/enrollment-profiles/$ProfileId/tokens" `
    -Headers $adm -Body '{}'
Write-Host "token_id  = $($tok.token_id)"
Write-Host "expires   = $($tok.expires_at)"

Write-Host '--- 2. Enroll device ---' -ForegroundColor Cyan
$enrollBody = @{
    enrollment_token = $tok.token
    agent_version    = '0.0.1'
    platform = @{ os = 'windows'; build = '10.0.26200'; arch = 'x64' }
    hardware = @{ hostname = 'dev-box-01'; serial = 'ABC123'; manufacturer = 'Dell'; model = 'Latitude 7440' }
} | ConvertTo-Json -Depth 5
$dev = Invoke-RestMethod -Method Post -Uri "$ApiBaseUrl/api/v1/device/enroll" `
    -ContentType 'application/json' -Body $enrollBody
$DeviceId = $dev.device_id
Write-Host "device_id = $DeviceId"

Write-Host '--- 3. Initial check-in (no assignment yet) ---' -ForegroundColor Cyan
$ciBody = @{
    device_id        = $DeviceId
    agent_version    = '0.0.1'
    os_build         = '10.0.26200'
    nonce            = New-Nonce
    client_timestamp = Now-Iso
} | ConvertTo-Json
$ci = Invoke-RestMethod -Method Post -Uri "$ApiBaseUrl/api/v1/device/checkin" `
    -Headers @{ 'X-Device-Id' = $DeviceId; 'Content-Type' = 'application/json' } -Body $ciBody
Write-Host "app_assignments = $($ci.app_assignments.Count)  (expect 0)"

Write-Host '--- 4. Create application ---' -ForegroundColor Cyan
$appBody = @{
    name        = '7-Zip'
    publisher   = 'Igor Pavlov'
    description = 'Free file archiver'
    category    = 'utility'
} | ConvertTo-Json
$app = Invoke-RestMethod -Method Post -Uri "$ApiBaseUrl/api/v1/admin/applications" -Headers $adm -Body $appBody
Write-Host "application_id = $($app.id)"

Write-Host '--- 5. Create application version ---' -ForegroundColor Cyan
$verBody = @{
    version              = '24.07'
    architecture         = 'x64'
    install_command      = '7z2407-x64.exe /S'
    uninstall_command    = '"C:/Program Files/7-Zip/Uninstall.exe" /S'
    install_context      = 'system'
    install_timeout_secs = 1800
    restart_behavior     = 'never'
    return_codes         = @{ success = @(0); reboot_required = @(3010) }
} | ConvertTo-Json -Depth 5
$ver = Invoke-RestMethod -Method Post -Uri "$ApiBaseUrl/api/v1/admin/applications/$($app.id)/versions" `
    -Headers $adm -Body $verBody
Write-Host "version_id = $($ver.id)"

Write-Host '--- 6. Attach package metadata ---' -ForegroundColor Cyan
$pkgBody = @{
    object_key    = '7zip/24.07/7z2407-x64.exe'
    size_bytes    = 1572864
    sha256_hex    = ('0' * 64)
    file_name     = '7z2407-x64.exe'
    content_type  = 'application/x-msdownload'
    signature_hex = $null
} | ConvertTo-Json
$pkg = Invoke-RestMethod -Method Post -Uri "$ApiBaseUrl/api/v1/admin/application-versions/$($ver.id)/package" `
    -Headers $adm -Body $pkgBody
Write-Host "package_id = $($pkg.id)"

Write-Host '--- 7. Assign version to device ---' -ForegroundColor Cyan
$asnBody = @{
    application_version_id = $ver.id
    device_id              = $DeviceId
    intent                 = 'required'
    priority               = 100
} | ConvertTo-Json
$asn = Invoke-RestMethod -Method Post -Uri "$ApiBaseUrl/api/v1/admin/application-assignments" `
    -Headers $adm -Body $asnBody
Write-Host "assignment_id = $($asn.id)"

Write-Host '--- 8. Re-checkin: assignment should appear ---' -ForegroundColor Cyan
$ciBody2 = @{
    device_id        = $DeviceId
    agent_version    = '0.0.1'
    os_build         = '10.0.26200'
    nonce            = New-Nonce
    client_timestamp = Now-Iso
} | ConvertTo-Json
$ci2 = Invoke-RestMethod -Method Post -Uri "$ApiBaseUrl/api/v1/device/checkin" `
    -Headers @{ 'X-Device-Id' = $DeviceId; 'Content-Type' = 'application/json' } -Body $ciBody2
Write-Host "app_assignments = $($ci2.app_assignments.Count)  (expect 1)"
if ($ci2.app_assignments.Count -lt 1) {
    throw 'Re-checkin did not return the new assignment'
}
$ci2.app_assignments[0] | Format-List name, version, intent, priority |
    Out-String | Write-Host

Write-Host '--- 9. Post status: installed ---' -ForegroundColor Cyan
$now = Now-Iso
$stBody = @{
    device_id         = $DeviceId
    agent_version     = '0.0.1'
    reported_at       = $now
    deployment_status = @(@{
        assignment_id = $asn.id
        state         = 'installed'
        exit_code     = 0
        started_at    = $now
        completed_at  = $now
        last_error    = $null
        logs_ref      = $null
        attempt       = 1
    })
    update_status     = @()
    inventory         = $null
    compliance        = $null
} | ConvertTo-Json -Depth 5
Invoke-RestMethod -Method Post -Uri "$ApiBaseUrl/api/v1/device/status" `
    -Headers @{ 'X-Device-Id' = $DeviceId; 'Content-Type' = 'application/json' } -Body $stBody | Out-Null
Write-Host '202 Accepted'

Write-Host ''
Write-Host 'MVP loop completed end-to-end.' -ForegroundColor Green
