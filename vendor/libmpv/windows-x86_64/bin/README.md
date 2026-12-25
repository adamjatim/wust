# Local libmpv runtime (Windows x86_64)

Copy or extract the contents of a compatible **Windows x86_64 libmpv runtime**
package into this directory:

`vendor/libmpv/windows-x86_64/bin/`

The directory should contain:

- `libmpv-2.dll` (preferred) or `mpv-2.dll`
- Every dependent DLL shipped alongside that library by the same runtime package.

Do not copy only the main DLL if the archive includes additional runtime DLLs.
Keep the files from one package/build together; do not mix versions or builds.

After copying the files, run from the repository root:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/setup-libmpv.ps1
```

The script checks the expected library, lists runtime DLLs, and prints SHA-256
hashes. It does not download the package or validate its license/build options.

The runtime binaries are intentionally excluded from Git. Do not redistribute
them until the exact archive, transitive dependencies, corresponding source,
build recipe, and license notices have been audited.
