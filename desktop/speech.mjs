import { execFile } from 'node:child_process';
import fs from 'node:fs/promises';
import { join } from 'node:path';
import { tmpdir } from 'node:os';
import { promisify } from 'node:util';

const run=promisify(execFile);
const script=String.raw`
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
Add-Type -AssemblyName System.Speech
$available = [System.Speech.Recognition.SpeechRecognitionEngine]::InstalledRecognizers()
$french = $available | Where-Object { $_.Culture.TwoLetterISOLanguageName -eq 'fr' } | Select-Object -First 1
if ($null -eq $french) { exit 21 }
$engine = [System.Speech.Recognition.SpeechRecognitionEngine]::new($french)
try {
  $engine.LoadGrammar([System.Speech.Recognition.DictationGrammar]::new())
  $engine.SetInputToWaveFile($env:ASTERELLE_SPEECH_FILE)
  $segments = @()
  while ($null -ne ($part = $engine.Recognize())) { $segments += $part.Text }
  [Console]::Write(($segments -join ' '))
} finally { $engine.Dispose() }
`;
export async function transcribeWindows(bytes) {
  if(process.platform!=='win32') throw new Error('La reconnaissance vocale Windows est indisponible.');
  if(!(bytes instanceof Uint8Array)||bytes.byteLength<46||bytes.byteLength>900_000) throw new Error('Enregistrement vocal vide ou trop long.');
  const raw=Buffer.from(bytes);
  if(raw.toString('ascii',0,4)!=='RIFF'||raw.toString('ascii',8,12)!=='WAVE') throw new Error('Format audio non reconnu.');
  const dir=await fs.mkdtemp(join(tmpdir(),'asterelle-voix-'));
  const waveform=join(dir,'voix.wav');
  try {
    await fs.writeFile(waveform,raw,{flag:'wx',mode:0o600});
    const executable=join(process.env.SystemRoot||'C:\\Windows','System32','WindowsPowerShell','v1.0','powershell.exe');
    const {stdout}=await run(executable,['-NoProfile','-NonInteractive','-EncodedCommand',Buffer.from(script,'utf16le').toString('base64')],{
      env:{...process.env,ASTERELLE_SPEECH_FILE:waveform},windowsHide:true,timeout:30_000,maxBuffer:64_000
    });
    if(!stdout.trim()) throw new Error('Aucun mot n’a été reconnu.');
    return stdout.trim();
  } catch(error) {
    if(error.code===21) throw new Error('Installez la reconnaissance vocale française dans les options de langue de Windows.');
    if(error.killed) throw new Error('Délai de transcription locale dépassé.');
    if(error.stderr || error.code) throw new Error('La reconnaissance vocale Windows n’a pas pu lire cet enregistrement.');
    throw error;
  } finally {await fs.rm(dir,{recursive:true,force:true});}
}
