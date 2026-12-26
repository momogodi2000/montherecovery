// SPDX-License-Identifier: GPL-3.0-or-later
// Build a new image only, without raw devices or administrative rights.
const fs = require("node:fs/promises");
const {execFileSync} = require("node:child_process");
const {withMountedDisk} = require("ext2fs");
const path = require("node:path");
const os = require("node:os");

async function main() {
  const directory = await fs.mkdtemp(path.join(os.tmpdir(), "monthe-ext-"));
  const image = path.join(directory, "linux.img");
  const block = process.argv[2] || "4096";
  if (!["1024", "4096"].includes(block)) throw Error("block");
  execFileSync("mke2fs", ["-q","-t","ext4","-I","256","-b",block,
    "-O","metadata_csum,64bit,flex_bg",image,String((32 << 20) / Number(block))]);
  const handle = await fs.open(image, "r+");
  try {
    const disk = {read:handle.read.bind(handle),write:handle.write.bind(handle),
                  flush:handle.sync.bind(handle)};
    await withMountedDisk(disk, 0, async ({promises: volume})=>{
      await volume.mkdir("/folder");
      await volume.writeFile("/short.txt",Buffer.from("Monthe Recovery"));
      await volume.writeFile("/folder/été long.bin", Buffer.from(Array.from({length:79997},(_,i)=>i%251)));
      await volume.writeFile("/empty.txt",Buffer.alloc(0));
    });
  } finally {await handle.close();}
  console.log(image);
}
main().catch(e=>{console.error(e);process.exitCode=1});
