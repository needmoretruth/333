# Installs nothing. On Windows, 333 comes as 333 Standard, which carries 333-nano.
#
#   irm https://the333.dev/install.ps1 | iex
#
# This address once installed the first 333 program. It now says where the Windows installer
# is, and changes nothing on this machine. In plain ASCII, so that Windows PowerShell 5.1 and
# PowerShell 7 read it the same way.

& {
    $setup = 'https://github.com/needmoretruth/333/releases/latest/download/333-Standard-windows-x86_64-setup.exe'
    Write-Output 'On Windows, 333 comes as 333 Standard, the desktop app. It carries 333-nano.'
    Write-Output "Installer: $setup"
    Write-Output 'Every file, and how to check it: https://the333.dev/start'
    Write-Output 'For 333-nano alone, run the Linux one in WSL2: curl -fsSL https://the333.dev/install.sh | sh'
}
