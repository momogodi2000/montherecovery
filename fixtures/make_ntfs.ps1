# SPDX-License-Identifier: GPL-3.0-or-later
param([Parameter(Mandatory)][string]$Library)
$ErrorActionPreference='Stop'
foreach ($module in 'Streams','Core','Ntfs') {
    Add-Type -Path (Join-Path $Library "DiscUtils.$module.dll")
}
$folder=[IO.Directory]::CreateTempSubdirectory('monthe-ntfs-')
$path=Join-Path $folder.FullName 'windows.img'
$stream=[IO.File]::Open($path,[IO.FileMode]::CreateNew)
try {
    $stream.SetLength(64MB)
    $geometry=[DiscUtils.Geometry]::FromCapacity($stream.Length)
    $boot=[byte[]]::new(8192)
    $boot[510]=0x55
    $boot[511]=0xaa
    $volume=[DiscUtils.Ntfs.NtfsFileSystem]::Format($stream,'LAB',$geometry,0,($stream.Length/512),$boot)
    try {
        $volume.CreateDirectory('folder')
        $data=[byte[]]::new(79997)
        for($i=0;$i -lt $data.Length;$i++){ $data[$i]=$i%251 }
        $entries=@{'short.txt'=[Text.Encoding]::UTF8.GetBytes('Monthe Recovery');'folder\été long.bin'=$data;'empty.txt'=[byte[]]::new(0)}
        foreach($name in $entries.Keys){
            $handle=$volume.OpenFile($name,[IO.FileMode]::CreateNew)
            try {$handle.Write($entries[$name],0,$entries[$name].Length)}
            finally {$handle.Dispose()}
        }
    } finally {$volume.Dispose()}
} finally {$stream.Dispose()}
$path

