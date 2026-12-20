$ErrorActionPreference='Stop'
[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
for($attempt=0;$attempt -lt 40;$attempt++){
    $p=Join-Path $PSScriptRoot 'inbox.txt'
    if(Test-Path -LiteralPath $p){
        $token=[IO.File]::ReadAllText($p).Trim()
        if($token -eq 'STOP'){ Write-Output 'STOP';return }
        if($token -match '^[a-f0-9]{16}$'){
            $reply=Join-Path $PSScriptRoot ("out-"+$token+".md")
            $end='END-'+$token
            if(!(Test-Path -LiteralPath $reply) -or !([IO.File]::ReadAllText($reply).TrimEnd().EndsWith($end))){
                $file=Join-Path $PSScriptRoot ("in-"+$token+".md")
                Write-Output "读取任务 $file"
                Write-Output "写入回复 $reply"
                Write-Output "末行标记 $end"
                return
            }
        }
    }
    Start-Sleep -Milliseconds 1000
}
Write-Output '等待中，请继续执行接收命令。'
