# DesktopHut reverse-engineering notes

## Scope and method

This document records observations from static inspection of the user-supplied `DesktopHut.exe`. The executable was not run. No source code was recovered, and no complete IL decompilation has been performed. Observations below are separated from hypotheses.

## Sample identity

- File: `DesktopHut.exe`
- Size: 798,720 bytes (780 KiB)
- Format: PE32, GUI subsystem, Intel 386
- CLR directory present; import table references `mscoree.dll!_CorExeMain`
- SHA-256: `da7c351058ab36832bc6e58fc178c718b45fb28edc30954e0896d8c61b38d8f5`
- PE timestamp reported by `objdump`: 2017-07-02 21:55:11 (metadata value; not proof of release date)

## Directly observed strings / metadata

| Observation | Evidence | Confidence |
|---|---|---|
| .NET managed executable | CLR runtime header and `_CorExeMain` import | High |
| WPF-related assemblies/resources | `PresentationFramework`, `WindowsBase`, `System.Xaml`, `.baml`, `.xaml` resource names | High |
| Desktop integration references | `Progman`, `WorkerW`, `SHELLDLL_DefView`, `EnumWindows`, `SetParent` | High that strings/references exist; not proof of exact call sequence |
| Media playback references | `MediaElement`, `MediaPlayer`, `MediaEnded`, `playingFile` | High that references exist; runtime behavior not verified |
| Product/version metadata | `DesktopHut`, assembly version `4.0.0.0`, copyright strings mentioning 2017–2018 | High that metadata strings exist |
| Build path | PDB path includes `AnimaPaper-master/.../DesktopHut.pdb` | High that path is embedded; provenance not established |

## Working hypotheses (not confirmed)

1. The program likely uses WPF for its control interface.
2. It likely uses Win32 window discovery/reparenting techniques involving desktop shell windows to place animated content behind desktop icons.
3. WPF media classes likely support at least some video playback workflow.

These hypotheses require IL inspection and controlled runtime observation on an isolated Windows test machine. In particular, the presence of `WorkerW` does not prove which window is selected, when it is selected, or how failures are handled.

## Follow-up research plan

- Preserve the original sample and record its hash before every analysis session.
- Inspect assembly metadata and IL with a trusted .NET decompiler in an isolated environment.
- Record method names, API call order, window class names, and error handling without copying proprietary implementation code.
- Runtime-test only in a disposable Windows VM; observe process tree, window hierarchy, CPU, memory, file/network activity, and behavior across Explorer restarts.
- Compare observations against documented Windows APIs and implement Wust independently.

## Security precautions

Do not run the supplied executable on a production machine. Static strings and metadata are not a malware verdict. If runtime analysis becomes necessary, use a disposable VM with snapshots, no sensitive files, and restricted networking.
