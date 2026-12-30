#requires -Version 5.1
[CmdletBinding()]
param(
    [string]$Version,
    [string]$Target,
    [string]$ReleaseBase,
    [string]$InstallDir,
    [switch]$Recover
)
if ($PSBoundParameters.ContainsKey('Verbose') -and [bool]$PSBoundParameters['Verbose']) {
    [Console]::Error.WriteLine('Kuru bootstrap direct checkpoint: script entered')
    [Console]::Error.Flush()
}
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 2.0
# Load the two stock modules this script uses from their exact PSHOME manifests
# before the first command outside Microsoft.PowerShell.Core. A bare first cmdlet
# would enter module auto-discovery, which analyzes every module on the default
# path and can stall indefinitely on a fresh profile's cold analysis cache.
# Other modules keep ordinary autoloading; imports stay off the -Verbose stream.
$null = Microsoft.PowerShell.Core\Import-Module -Name ([IO.Path]::Combine($PSHOME, 'Modules\Microsoft.PowerShell.Management\Microsoft.PowerShell.Management.psd1')) -Verbose:$false -ErrorAction Stop
if ($PSBoundParameters.ContainsKey('Verbose') -and [bool]$PSBoundParameters['Verbose']) {
    [Console]::Error.WriteLine('Kuru bootstrap direct checkpoint: management module ready')
    [Console]::Error.Flush()
}
$null = Microsoft.PowerShell.Core\Import-Module -Name ([IO.Path]::Combine($PSHOME, 'Modules\Microsoft.PowerShell.Utility\Microsoft.PowerShell.Utility.psd1')) -Verbose:$false -ErrorAction Stop
if ($PSBoundParameters.ContainsKey('Verbose') -and [bool]$PSBoundParameters['Verbose']) {
    [Console]::Error.WriteLine('Kuru bootstrap direct checkpoint: utility module ready')
    [Console]::Error.Flush()
}
Write-Verbose 'Kuru bootstrap phase: entered'

# This is the compiler-free entrypoint. Add-Type uses the compiler shipped with
# stock Windows PowerShell/.NET, never a downloaded compiler or candidate exe.
# The small native bridge retains authority across path checks and publication.
# CreateFile/MoveFileEx/LockFileEx contracts:
# https://learn.microsoft.com/windows/win32/api/fileapi/nf-fileapi-createfilew
# https://learn.microsoft.com/windows/win32/api/fileapi/nf-fileapi-lockfileex
# https://learn.microsoft.com/windows/win32/api/winbase/nf-winbase-movefileexw
# IsWow64Process2 (Windows 10 1511+) reports the native machine even to an
# emulated or WOW64 process, whose environment reports the emulated view:
# https://learn.microsoft.com/windows/win32/api/wow64apiset/nf-wow64apiset-iswow64process2
# Add-Type definitions survive script invocations. Keep this bridge distinct
# from the 128 MiB helper that an earlier installer may have already loaded.
if (-not ('Kuru.Bootstrap.NativeV2' -as [type])) {
if ($PSBoundParameters.ContainsKey('Verbose') -and [bool]$PSBoundParameters['Verbose']) {
    [Console]::Error.WriteLine('Kuru bootstrap direct checkpoint: native bridge starting')
    [Console]::Error.Flush()
}
Write-Verbose 'Kuru bootstrap phase: loading native bridge'
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Diagnostics;
using System.IO;
using System.IO.Compression;
using System.Net;
using System.Runtime.InteropServices;
using System.Security.AccessControl;
using System.Security.Cryptography;
using System.Security.Principal;
using System.Text;
using Microsoft.Win32.SafeHandles;

namespace Kuru.Bootstrap {
public static class NativeV2 {
    public const int Limit = 512 * 1024 * 1024;
    public const int LocalImageLimit = 1024 * 1024 * 1024;
    public const int LegacyHelperLimit = 128 * 1024 * 1024;
    const uint Read = 0x80000000, Write = 0x40000000, ReadControl = 0x20000;
    const uint NoFollow = 0x00200000, DirectoryFlag = 0x02000000;
    const uint ShareRead = 1, ShareWrite = 2, ShareDelete = 4;
    [StructLayout(LayoutKind.Sequential)] struct SecurityAttributes {
        public int size; public IntPtr descriptor; public int inherit;
    }
    [StructLayout(LayoutKind.Sequential)] struct FileTime { public uint low, high; }
    [StructLayout(LayoutKind.Sequential)] struct FileInfo {
        public uint attributes; public FileTime created, accessed, written;
        public uint volume, sizeHigh, sizeLow, links, indexHigh, indexLow;
    }
    [StructLayout(LayoutKind.Sequential)] struct Overlapped {
        public UIntPtr internalLow, internalHigh; public uint offset, offsetHigh; public IntPtr signal;
    }
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
    static extern SafeFileHandle CreateFileW(string path, uint access, uint share, IntPtr security, uint disposition, uint flags, IntPtr template);
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
    static extern bool CreateDirectoryW(string path, ref SecurityAttributes security);
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
    static extern bool MoveFileExW(string source, string target, uint flags);
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
    static extern bool DeleteFileW(string path);
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
    static extern bool RemoveDirectoryW(string path);
    [DllImport("kernel32.dll", SetLastError=true)]
    static extern bool GetFileInformationByHandle(SafeFileHandle handle, out FileInfo info);
    [DllImport("kernel32.dll", SetLastError=true)]
    static extern bool GetFileInformationByHandleEx(SafeFileHandle handle, int kind, byte[] data, uint size);
    [DllImport("kernel32.dll", SetLastError=true)] static extern uint GetFileType(SafeFileHandle handle);
    [DllImport("kernel32.dll", SetLastError=true)]
    static extern bool LockFileEx(SafeFileHandle handle, uint flags, uint reserved, uint low, uint high, ref Overlapped overlapped);
    [DllImport("advapi32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
    static extern bool ConvertStringSecurityDescriptorToSecurityDescriptorW(string text, uint revision, out IntPtr descriptor, out uint size);
    [DllImport("advapi32.dll")] static extern uint GetSecurityInfo(SafeFileHandle handle, int kind, uint fields, out IntPtr owner, out IntPtr group, out IntPtr dacl, out IntPtr sacl, out IntPtr descriptor);
    [DllImport("advapi32.dll")] static extern uint GetSecurityDescriptorLength(IntPtr descriptor);
    [DllImport("kernel32.dll")] static extern IntPtr LocalFree(IntPtr value);
    [DllImport("kernel32.dll", SetLastError=true)]
    static extern bool IsWow64Process2(IntPtr process, out ushort processMachine, out ushort nativeMachine);

    static Exception Error(string message) { return new IOException(message, new Win32Exception(Marshal.GetLastWin32Error())); }
    // The operating system's native machine, never an environment variable:
    // PROCESSOR_ARCHITECTURE and PROCESSOR_ARCHITEW6432 describe the calling
    // process's emulated view under x64 emulation or WOW64.
    public static ushort NativeMachine() {
        ushort processMachine, nativeMachine;
        using (Process self = Process.GetCurrentProcess()) {
            if (!IsWow64Process2(self.Handle, out processMachine, out nativeMachine)) throw Error("cannot determine the native machine architecture");
        }
        return nativeMachine;
    }
    // The Windows catalog targets and their PE machine values.
    public static string MachineTarget(ushort machine) {
        if (machine == 0x8664) return "x86_64-pc-windows-msvc";
        if (machine == 0xAA64) return "aarch64-pc-windows-msvc";
        throw new InvalidDataException("unsupported Windows machine 0x" + machine.ToString("X4") + "; Kuru supports x64 (0x8664) and ARM64 (0xAA64)");
    }
    public static ushort TargetMachine(string target) {
        if (target == "x86_64-pc-windows-msvc") return 0x8664;
        if (target == "aarch64-pc-windows-msvc") return 0xAA64;
        throw new InvalidDataException("unsupported Windows target: " + target);
    }
    public static string[] WindowsTargets() { return new string[]{ MachineTarget(0x8664), MachineTarget(0xAA64) }; }
    static string MachineName(ushort machine) { return machine == 0xAA64 ? "ARM64" : machine == 0x8664 ? "x64" : "0x" + machine.ToString("X4"); }
    static void Require(bool condition, string message) { if (!condition) throw new InvalidDataException(message); }
    static string Extended(string path) { return "\\\\?\\" + path; }
    public static string PathName(string path) {
        Require(!String.IsNullOrWhiteSpace(path) && path.IndexOfAny(new char[]{'\0','\r','\n'}) < 0, "invalid installation path");
        if (path.StartsWith("\\\\?\\", StringComparison.Ordinal)) path = path.Substring(4);
        path = path.Replace('/','\\');
        // Framework GetFullPath trims trailing periods/spaces. Reject native
        // aliases before normalization can erase that evidence; explicit dot
        // navigation is resolved only after the remaining components pass.
        string[] raw = path.Split('\\');
        for (int i=0;i<raw.Length;i++) {
            if (i==0 && raw[i].Length==2 && Char.IsLetter(raw[i][0]) && raw[i][1]==':' && path.Length>2 && path[2]=='\\') continue;
            if (raw[i].Length==0 || raw[i]=="." || raw[i]=="..") continue;
            Component(raw[i]);
        }
        string full = Path.GetFullPath(path).TrimEnd('\\');
        Require(full.Length >= 3 && full[1] == ':' && full[2] == '\\' && Char.IsLetter(full[0]) && full.Length < 32000, "installation requires a local absolute drive path");
        foreach (string part in full.Substring(3).Split('\\')) Component(part);
        return full;
    }
    public static string RecordedLaunchPath(string path) {
        // Validate through the normal checked-path policy, but do not expand
        // an already absolute receipt spelling from 8.3 to a long name. The
        // loaded image section may retain the first launch's opened spelling;
        // the trusted helper must perform its unchanged loaded-file check.
        PathName(path);
        if (path.StartsWith("\\\\?\\", StringComparison.Ordinal)) path = path.Substring(4);
        path = path.Replace('/','\\');
        Require(path.Length >= 3 && Char.IsLetter(path[0]) && path[1] == ':' && path[2] == '\\', "recorded helper requires an absolute drive path");
        foreach (string part in path.Substring(3).Split('\\')) Component(part);
        return path;
    }
    public static void Component(string value) {
        Require(!String.IsNullOrEmpty(value) && value != "." && value != ".." && value.Length <= 255 && value.IndexOfAny(new char[]{'\\','/',':','\0','\r','\n','"','<','>','|','?','*'}) < 0 && !value.EndsWith(".") && !value.EndsWith(" "), "ambiguous Windows path component");
        foreach (char c in value) Require(c >= 32, "control character in path");
        string stem = value.Split('.')[0].ToUpperInvariant();
        Require(stem != "CON" && stem != "PRN" && stem != "AUX" && stem != "NUL" && stem != "CONIN$" && stem != "CONOUT$" && !(stem.Length == 4 && (stem.StartsWith("COM") || stem.StartsWith("LPT")) && "123456789\u00b9\u00b2\u00b3".IndexOf(stem[3]) >= 0), "reserved Windows device path");
    }
    static SafeFileHandle Open(string path, bool directory, bool write, uint disposition, bool movable) {
        SafeFileHandle handle = CreateFileW(Extended(path), ReadControl | (directory ? 0u : Read) | (write ? Write : 0u), ShareRead | (directory || write ? ShareWrite : 0u) | (movable ? ShareDelete : 0u), IntPtr.Zero, disposition, NoFollow | (directory ? DirectoryFlag : 0u), IntPtr.Zero);
        if (handle.IsInvalid) { handle.Dispose(); throw Error("cannot open checked path: " + path); }
        try { Info(handle, directory); return handle; } catch { handle.Dispose(); throw; }
    }
    static FileInfo Info(SafeFileHandle handle, bool directory) {
        FileInfo info;
        if (!GetFileInformationByHandle(handle, out info)) throw Error("cannot inspect file metadata");
        Require(GetFileType(handle) == 1 && (info.attributes & 0x400) == 0 && ((info.attributes & 0x10) != 0) == directory, "reparse points or non-regular objects are forbidden");
        if (!directory) Require(info.links == 1, "hard-linked files are forbidden");
        return info;
    }
    public static byte[] Identity(SafeFileHandle handle) {
        byte[] value = new byte[24];
        if (!GetFileInformationByHandleEx(handle, 18, value, 24)) throw Error("filesystem cannot supply full native identity");
        return value;
    }
    public static bool Equal(byte[] left, byte[] right) {
        if (left == null || right == null || left.Length != right.Length) return false;
        int difference = 0; for (int i = 0; i < left.Length; i++) difference |= left[i] ^ right[i];
        return difference == 0;
    }
    static void Private(SafeFileHandle handle, bool protectedDacl) {
        IntPtr owner, group, dacl, sacl, descriptor;
        uint error = GetSecurityInfo(handle, 1, 5, out owner, out group, out dacl, out sacl, out descriptor);
        if (error != 0) throw new IOException("cannot inspect private ACL", new Win32Exception((int)error));
        try {
            uint length = GetSecurityDescriptorLength(descriptor);
            Require(length > 0 && length <= 65536, "invalid security descriptor length");
            byte[] bytes = new byte[length]; Marshal.Copy(descriptor, bytes, 0, bytes.Length);
            RawSecurityDescriptor sd = new RawSecurityDescriptor(bytes, 0);
            Require(sd.DiscretionaryAcl != null && (!protectedDacl || (sd.ControlFlags & ControlFlags.DiscretionaryAclProtected) != 0), "private ACL must be present and protected");
            using (WindowsIdentity token = WindowsIdentity.GetCurrent()) {
                bool ownerRights = false, userAccess = false;
                foreach (GenericAce ace in sd.DiscretionaryAcl) {
                    CommonAce common = ace as CommonAce;
                    Require(common != null && !common.IsCallback, "unsupported private ACL entry");
                    if ((common.AceFlags & AceFlags.InheritOnly) != 0) continue;
                    Require(common.AceQualifier == AceQualifier.AccessAllowed || common.AceQualifier == AceQualifier.AccessDenied, "unsupported private ACL qualifier");
                    if (common.AceQualifier == AceQualifier.AccessDenied) continue;
                    if (common.SecurityIdentifier.Value == "S-1-3-4") { Require(common.AccessMask == 0, "owner-rights entry grants access"); ownerRights = true; }
                    else if (common.AccessMask != 0) { Require(common.SecurityIdentifier.Equals(token.User), "private ACL grants another principal access"); userAccess = true; }
                }
                Require(userAccess && sd.Owner != null && (sd.Owner.Equals(token.User) || (sd.Owner.Equals(token.Owner) && ownerRights)), "private ACL owner is not the current user or restricted token owner");
            }
        } finally { if (descriptor != IntPtr.Zero) LocalFree(descriptor); }
    }
    static void NewDirectory(string path, bool privateDirectory) {
        IntPtr descriptor = IntPtr.Zero;
        try {
            if (privateDirectory) using (WindowsIdentity token = WindowsIdentity.GetCurrent()) {
                uint length;
                if (!ConvertStringSecurityDescriptorToSecurityDescriptorW("O:" + token.User.Value + "D:P(A;OICI;FA;;;" + token.User.Value + ")(A;OICI;0x00000000;;;OW)", 1, out descriptor, out length)) throw Error("cannot construct private directory ACL");
            }
            SecurityAttributes security = new SecurityAttributes(); security.size = Marshal.SizeOf(typeof(SecurityAttributes)); security.descriptor = descriptor;
            if (!CreateDirectoryW(Extended(path), ref security)) {
                int code = Marshal.GetLastWin32Error();
                if (code != 183) throw new IOException("cannot create directory", new Win32Exception(code));
            }
        } finally { if (descriptor != IntPtr.Zero) LocalFree(descriptor); }
    }
    public sealed class DirectoryLease : IDisposable {
        readonly List<SafeFileHandle> handles = new List<SafeFileHandle>();
        public readonly string Path;
        public bool PublicationUncertain { get; internal set; }
        public byte[] Id { get { return Identity(handles[handles.Count - 1]); } }
        public DirectoryLease(string path, bool create, bool privateFinal) {
            Path = PathName(path);
            try {
                string current = Path.Substring(0, 3);
                handles.Add(Open(current, true, false, 3, false));
                string[] parts = Path.Substring(3).Split('\\');
                for (int i = 0; i < parts.Length; i++) {
                    current = System.IO.Path.Combine(current, parts[i]);
                    if (create) NewDirectory(current, privateFinal && i == parts.Length - 1);
                    SafeFileHandle handle = Open(current, true, false, 3, false);
                    handles.Add(handle);
                    if (privateFinal && i == parts.Length - 1) Private(handle, true);
                }
            } catch { Dispose(); throw; }
        }
        public string Child(string name) { Component(name); return System.IO.Path.Combine(Path, name); }
        public void Verify() {
            using (SafeFileHandle check = Open(Path, true, false, 3, false)) Require(Equal(Id, Identity(check)), "held directory identity changed");
        }
        public void Dispose() { for (int i = handles.Count - 1; i >= 0; i--) handles[i].Dispose(); handles.Clear(); }
    }
    public sealed class FileLease : IDisposable {
        public readonly FileStream Stream;
        public readonly byte[] Id;
        public FileLease(string path, bool privateFile, bool write, uint disposition) : this(path,privateFile,write,disposition,true) {}
        internal FileLease(string path, bool privateFile, bool write, uint disposition, bool movable) {
            SafeFileHandle handle = Open(path, false, write, disposition, movable);
            try {
                if (privateFile) Private(handle, false);
                Id = Identity(handle);
                Stream = new FileStream(handle, write ? FileAccess.ReadWrite : FileAccess.Read, 65536, false);
            } catch { handle.Dispose(); throw; }
        }
        public void Dispose() { Stream.Dispose(); }
    }
    public static bool Exists(string path) {
        // GetFileAttributes does not hide dangling reparse points like File.Exists.
        using (SafeFileHandle handle = CreateFileW(Extended(path), ReadControl, ShareRead | ShareWrite | ShareDelete, IntPtr.Zero, 3, NoFollow | DirectoryFlag, IntPtr.Zero)) {
            if (!handle.IsInvalid) return true;
            int code = Marshal.GetLastWin32Error();
            if (code == 2 || code == 3) return false;
            throw new IOException("cannot inspect destination", new Win32Exception(code));
        }
    }
    public static FileLease Lock(DirectoryLease state) {
        state.Verify();
        FileLease file = new FileLease(state.Child("install.lock"), true, true, 4, false);
        try {
            Overlapped overlapped = new Overlapped();
            // Rust File::try_lock locks the same entire file range on Windows.
            if (!LockFileEx(file.Stream.SafeFileHandle, 3, 0, UInt32.MaxValue, UInt32.MaxValue, ref overlapped)) throw Error("another update or recovery owns the installation");
            using (FileLease check = new FileLease(state.Child("install.lock"), true, true, 3, false)) Require(Equal(file.Id, check.Id), "installation lock identity changed");
            return file;
        } catch { file.Dispose(); throw; }
    }
    public static byte[] ReadBytes(FileLease file, int limit) {
        Require(file.Stream.Length <= limit, "file exceeds size limit"); file.Stream.Position = 0;
        using (MemoryStream output = new MemoryStream()) { Copy(file.Stream, output, limit); return output.ToArray(); }
    }
    static long Copy(Stream input, Stream output, int limit) {
        byte[] buffer = new byte[65536]; long count = 0;
        for (;;) {
            int read = input.Read(buffer, 0, Math.Min(buffer.Length, (int)(limit - count + 1)));
            if (read == 0) break;
            count += read; Require(count <= limit, "stream exceeds size limit"); output.Write(buffer, 0, read);
        }
        return count;
    }
    public static string Hash(byte[] value) { using (SHA256 hash = SHA256.Create()) return BitConverter.ToString(hash.ComputeHash(value)).Replace("-", "").ToLowerInvariant(); }
    public static string FileHash(FileLease file) { file.Stream.Position = 0; using (SHA256 hash = SHA256.Create()) return BitConverter.ToString(hash.ComputeHash(file.Stream)).Replace("-", "").ToLowerInvariant(); }
    public static byte[] Fetch(string origin, string name, int limit) {
        Component(name);
        if (!origin.StartsWith("https://", StringComparison.OrdinalIgnoreCase)) {
            using (DirectoryLease directory = new DirectoryLease(origin, false, false))
            using (FileLease file = new FileLease(directory.Child(name), false, false, 3)) return ReadBytes(file, limit);
        }
        Uri uri = new Uri(origin.TrimEnd('/') + "/" + name);
        for (int redirect = 0; redirect <= 8; redirect++) {
            Require(uri.Scheme == "https" && String.IsNullOrEmpty(uri.UserInfo) && String.IsNullOrEmpty(uri.Fragment), "download redirect is not plain HTTPS");
            HttpWebRequest request = (HttpWebRequest)WebRequest.Create(uri);
            // Bound the wait for a response and each silent stream read separately.
            request.AllowAutoRedirect = false; request.Timeout = 15000; request.ReadWriteTimeout = 15000;
            request.UseDefaultCredentials = false; request.Credentials = null; request.AutomaticDecompression = DecompressionMethods.None;
            request.UserAgent = "kuru-bootstrap";
            try {
                using (HttpWebResponse response = (HttpWebResponse)request.GetResponse()) {
                    int status = (int)response.StatusCode;
                    if (status >= 300 && status <= 399) { Require(redirect < 8 && response.Headers["Location"] != null, "too many or invalid download redirects"); uri = new Uri(uri, response.Headers["Location"]); continue; }
                    Require(status == 200 && response.ContentLength <= limit, "download failed or exceeds bounds");
                    using (Stream input = response.GetResponseStream()) using (MemoryStream output = new MemoryStream()) { Copy(input, output, limit); return output.ToArray(); }
                }
            } finally { request.Abort(); }
        }
        throw new IOException("download redirect limit exceeded");
    }
    static ushort U16(byte[] data, int at) { Require(at >= 0 && at <= data.Length - 2, "truncated ZIP record"); return BitConverter.ToUInt16(data, at); }
    static uint U32(byte[] data, int at) { Require(at >= 0 && at <= data.Length - 4, "truncated binary record"); return BitConverter.ToUInt32(data, at); }
    sealed class Record { public string name; public int offset, start, compressed, expanded; public uint crc; public ushort method; }
    // RFC 1951 framing only: stock .NET still performs payload decompression.
    // Framework DeflateStream can stop at source EOF without exposing whether
    // BFINAL completed, and may read ahead past it. Independently account for
    // every bit and expanded length before using that decoder. No reflection,
    // private runtime API or native zlib installation is required.
    sealed class Bits {
        // Above 256 MiB a bit offset no longer fits a signed 32-bit integer.
        readonly byte[] bytes; readonly int start, length; long position;
        public Bits(byte[] bytes, int start, int length) { this.bytes=bytes; this.start=start; this.length=length; }
        public int Read(int count) {
            Require(count >= 0 && count <= 16 && position <= length * 8L - count, "truncated DEFLATE block");
            int value=0; for (int i=0;i<count;i++,position++) value |= ((bytes[start+(int)(position>>3)] >> (int)(position&7)) & 1) << i;
            return value;
        }
        public int Stored() {
            position = (position+7) & ~7L;
            int count=Read(16), complement=Read(16);
            Require((count ^ complement) == 65535 && position <= length*8L-count*8, "invalid stored DEFLATE block");
            position += count*8; return count;
        }
        public void End() { Require((position+7)/8 == length, "trailing bytes after final DEFLATE block"); }
    }
    sealed class Huffman {
        readonly Dictionary<int,int> symbols = new Dictionary<int,int>();
        public Huffman(int[] lengths) {
            int[] counts=new int[16], next=new int[16];
            foreach(int size in lengths) { Require(size>=0 && size<=15,"invalid DEFLATE code length"); if(size!=0) counts[size]++; }
            int left=1, code=0;
            for(int size=1;size<=15;size++) { left=left*2-counts[size]; Require(left>=0,"oversubscribed DEFLATE tree"); code=(code+counts[size-1])*2; next[size]=code; }
            for(int symbol=0;symbol<lengths.Length;symbol++) {
                int size=lengths[symbol]; if(size==0) continue;
                int forward=next[size]++, reverse=0;
                for(int i=0;i<size;i++) { reverse=(reverse<<1)|(forward&1); forward>>=1; }
                symbols.Add((1<<size)|reverse,symbol);
            }
        }
        public int Read(Bits bits) {
            int code=0, symbol;
            for(int size=1;size<=15;size++) { code |= bits.Read(1) << (size-1); if(symbols.TryGetValue((1<<size)|code,out symbol)) return symbol; }
            throw new InvalidDataException("invalid DEFLATE Huffman code");
        }
    }
    static readonly int[] LengthBase={3,4,5,6,7,8,9,10,11,13,15,17,19,23,27,31,35,43,51,59,67,83,99,115,131,163,195,227,258};
    static readonly int[] LengthExtra={0,0,0,0,0,0,0,0,1,1,1,1,2,2,2,2,3,3,3,3,4,4,4,4,5,5,5,5,0};
    static readonly int[] DistanceBase={1,2,3,4,5,7,9,13,17,25,33,49,65,97,129,193,257,385,513,769,1025,1537,2049,3073,4097,6145,8193,12289,16385,24577};
    static readonly int[] DistanceExtra={0,0,0,0,1,1,2,2,3,3,4,4,5,5,6,6,7,7,8,8,9,9,10,10,11,11,12,12,13,13};
    static void DeflateFrame(byte[] bytes, Record record) {
        Bits bits=new Bits(bytes,record.start,record.compressed); long expanded=0; bool final=false;
        // Every block and symbol consumes bits of this bounded record.
        while(!final) {
            final=bits.Read(1)!=0; int kind=bits.Read(2);
            if(kind==0) expanded+=bits.Stored();
            else {
                Require(kind==1 || kind==2,"reserved DEFLATE block type");
                int[] literals, distances;
                if(kind==1) {
                    literals=new int[288]; distances=new int[32];
                    for(int n=0;n<288;n++) literals[n]=n<144?8:n<256?9:n<280?7:8;
                    for(int n=0;n<32;n++) distances[n]=5;
                } else {
                    int literalCount=bits.Read(5)+257, distanceCount=bits.Read(5)+1, codeCount=bits.Read(4)+4;
                    Require(literalCount<=286,"reserved DEFLATE literal code count");
                    // The wire order is fixed by RFC1951, independent of trees.
                    int[] order={16,17,18,0,8,7,9,6,10,5,11,4,12,3,13,2,14,1,15};
                    int[] codes=new int[19]; for(int n=0;n<codeCount;n++) codes[order[n]]=bits.Read(3);
                    Huffman lengths=new Huffman(codes); int[] values=new int[literalCount+distanceCount]; int at=0;
                    while(at<values.Length) {
                        int symbol=lengths.Read(bits);
                        if(symbol<=15) values[at++]=symbol;
                        else {
                            Require(symbol<=18 && (symbol!=16 || at>0),"invalid repeated DEFLATE code length");
                            int count=symbol==16?bits.Read(2)+3:symbol==17?bits.Read(3)+3:bits.Read(7)+11;
                            int value=symbol==16?values[at-1]:0;
                            Require(count<=values.Length-at,"DEFLATE code repeat exceeds tree");
                            for(int n=0;n<count;n++) values[at++]=value;
                        }
                    }
                    literals=new int[literalCount]; distances=new int[distanceCount]; Array.Copy(values,0,literals,0,literalCount); Array.Copy(values,literalCount,distances,0,distanceCount);
                    Require(literals[256]!=0,"DEFLATE tree has no end-of-block code");
                }
                Huffman literal=new Huffman(literals), distance=new Huffman(distances);
                for(;;) {
                    int symbol=literal.Read(bits);
                    if(symbol==256) break;
                    if(symbol<256) expanded++;
                    else {
                        Require(symbol<=285,"reserved DEFLATE length symbol");
                        int length=LengthBase[symbol-257]+bits.Read(LengthExtra[symbol-257]);
                        int code=distance.Read(bits); Require(code<30,"reserved DEFLATE distance symbol");
                        int offset=DistanceBase[code]+bits.Read(DistanceExtra[code]); Require(offset<=expanded,"DEFLATE backreference precedes output"); expanded+=length;
                    }
                    Require(expanded<=record.expanded,"DEFLATE output exceeds declared size");
                }
            }
            Require(expanded<=record.expanded,"DEFLATE output exceeds declared size");
        }
        bits.End(); Require(expanded==record.expanded,"DEFLATE framing output size mismatch");
    }
    static readonly uint[] CrcTable = MakeCrcTable();
    static uint[] MakeCrcTable() { uint[] table = new uint[256]; for (uint n = 0; n < 256; n++) { uint c = n; for (int k = 0; k < 8; k++) c = (c & 1) != 0 ? 0xedb88320 ^ (c >> 1) : c >> 1; table[n] = c; } return table; }
    public static Dictionary<string,byte[]> Members(byte[] bytes, bool support, ushort machine) {
        int limit = support ? 4 * 1024 * 1024 : Limit;
        int memberLimit = support ? 512 * 1024 : Limit;
        string[] allowed = support
            ? new string[]{"completions/kuru.bash","completions/_kuru","completions/kuru.fish","completions/kuru.ps1","man/kuru.1"}
            : new string[]{"kuru.exe","LICENSE","README.md"};
        int expectedCount = allowed.Length;
        Require(bytes.Length <= limit && bytes.Length >= 22, "ZIP exceeds bounds or is truncated");
        int end = bytes.Length - 22;
        Require(U32(bytes,end) == 0x06054b50 && U16(bytes,end+4) == 0 && U16(bytes,end+6) == 0 && U16(bytes,end+8) == expectedCount && U16(bytes,end+10) == expectedCount && U16(bytes,end+20) == 0, "ZIP has the wrong member count, disk or trailer");
        uint centralValue = U32(bytes,end+16), sizeValue = U32(bytes,end+12);
        Require((ulong)centralValue + sizeValue == (ulong)end, "ZIP central bounds disagree");
        int central = checked((int)centralValue), cursor = central; long total = 0;
        HashSet<string> names = new HashSet<string>(StringComparer.Ordinal); List<Record> records = new List<Record>();
        for (int index = 0; index < expectedCount; index++) {
            Require(U32(bytes,cursor) == 0x02014b50 && bytes[cursor+5] == 3 && (U16(bytes,cursor+6) == 10 || U16(bytes,cursor+6) == 20), "unsupported ZIP header or creator");
            Require(U16(bytes,cursor+8) == 0 && U16(bytes,cursor+30) == 0 && U16(bytes,cursor+32) == 0 && U16(bytes,cursor+34) == 0 && U16(bytes,cursor+36) == 0, "ZIP flags, extra fields or comments are forbidden");
            int length = U16(bytes,cursor+28); Require(cursor <= end - 46 - length, "truncated ZIP name");
            string name = Encoding.ASCII.GetString(bytes,cursor+46,length);
            Require(Array.IndexOf(allowed,name) >= 0 && names.Add(name), support ? "shell-support ZIP inventory must be exactly five support files without duplicates" : "ZIP inventory must be exactly kuru.exe, LICENSE and README.md without duplicates");
            uint expectedMode = !support && name == "kuru.exe" ? 0x81ed0000u : 0x81a40000u;
            Require(U32(bytes,cursor+38) == expectedMode, "ZIP entry is not a regular file with the expected mode");
            Record record = new Record(); record.name = name; record.offset = checked((int)U32(bytes,cursor+42)); record.method = U16(bytes,cursor+10); record.crc = U32(bytes,cursor+16); record.compressed = checked((int)U32(bytes,cursor+20)); record.expanded = checked((int)U32(bytes,cursor+24));
            Require((record.method == 0 || record.method == 8) && record.compressed <= limit && record.expanded <= memberLimit && (record.method != 0 || record.compressed == record.expanded), "ZIP compression or member size is invalid");
            if (support) Require(record.expanded > 0, "shell-support ZIP member is empty");
            if (name == "README.md") Require(record.expanded <= 65536, "release README exceeds size limit");
            total += record.expanded; Require(total <= limit, "expanded ZIP exceeds limit");
            Require(U32(bytes,record.offset) == 0x04034b50 && U16(bytes,record.offset+26) == length && U16(bytes,record.offset+28) == 0, "invalid ZIP local header");
            for (int n = 0; n < 22; n++) Require(bytes[record.offset+4+n] == bytes[cursor+6+n], "ZIP local metadata disagrees");
            for (int n = 0; n < length; n++) Require(bytes[record.offset+30+n] == bytes[cursor+46+n], "ZIP local names disagree");
            record.start = checked(record.offset + 30 + length); Require((long)record.start + record.compressed <= central, "ZIP data overlaps central directory"); records.Add(record); cursor += 46 + length;
        }
        Require(cursor == end, "unaccounted ZIP central bytes");
        records.Sort(delegate(Record a, Record b) { return a.offset.CompareTo(b.offset); });
        int next = 0; Dictionary<string,byte[]> outputFiles = new Dictionary<string,byte[]>(StringComparer.Ordinal);
        foreach (Record record in records) {
            Require(record.offset == next, "unaccounted or overlapping ZIP physical records"); next = checked(record.start + record.compressed);
            if(record.method==8) DeflateFrame(bytes,record);
            using (MemoryStream input = new MemoryStream(bytes,record.start,record.compressed,false))
            using (Stream decoded = record.method == 8 ? (Stream)new DeflateStream(input,CompressionMode.Decompress,true) : input)
            using (MemoryStream output = new MemoryStream()) {
                long count = Copy(decoded,output,record.expanded);
                Require(count == record.expanded && input.Position == record.compressed, "ZIP decoded size or compressed stream boundary disagrees");
                byte[] value = output.ToArray(); uint crc = UInt32.MaxValue;
                foreach (byte item in value) crc = CrcTable[(crc ^ item) & 255] ^ (crc >> 8);
                Require((crc ^ UInt32.MaxValue) == record.crc, "ZIP member CRC mismatch");
                outputFiles.Add(record.name,value);
            }
        }
        Require(next == central && outputFiles.Count == expectedCount, "ZIP members are absent or physical bytes are unaccounted");
        if (!support) { Require(outputFiles["kuru.exe"].Length > 0, "ZIP executable is empty"); Pe(outputFiles["kuru.exe"], machine); }
        return outputFiles;
    }
    public static byte[] Executable(byte[] bytes, ushort machine) { return Members(bytes,false,machine)["kuru.exe"]; }
    public static bool RequiresSupport(byte[] readme) {
        Require(readme.Length <= 65536, "release README exceeds size limit");
        string text = new UTF8Encoding(false,true).GetString(readme);
        Require(text.IndexOf('\0') < 0, "release README contains NUL bytes");
        string[] lines = text.Split('\n'); int count = 0;
        for (int i=0;i<lines.Length;i++) {
            if (lines[i].IndexOf("kuru-shell-support-format",StringComparison.Ordinal) < 0) continue;
            Require(i < 64 && lines[i] == "<!-- kuru-shell-support-format: 1 -->", "release README has an invalid shell-support marker");
            count++; Require(count == 1, "release README has duplicate shell-support markers");
        }
        return count == 1;
    }
    static void ExactChildren(DirectoryLease parent, string[] expected) {
        parent.Verify(); HashSet<string> names = new HashSet<string>(StringComparer.Ordinal);
        foreach (string path in Directory.GetFileSystemEntries(parent.Path)) {
            string name = System.IO.Path.GetFileName(path);
            Require(Array.IndexOf(expected,name) >= 0 && names.Add(name), "shell-support destination has unexpected entries");
        }
        Require(names.Count == expected.Length, "shell-support destination is incomplete");
        parent.Verify();
    }
    public static void PublishSupport(DirectoryLease install, string version, string target, Dictionary<string,byte[]> files) {
        install.Verify(); Component(version); Component(target);
        Require(files.Count == 5, "shell-support set is incomplete");
        using (DirectoryLease share = new DirectoryLease(install.Child("share"),true,true))
        using (DirectoryLease kuru = new DirectoryLease(share.Child("kuru"),true,true))
        using (DirectoryLease release = new DirectoryLease(kuru.Child(version),true,true))
        using (DirectoryLease selected = new DirectoryLease(release.Child(target),true,true))
        using (DirectoryLease completions = new DirectoryLease(selected.Child("completions"),true,true))
        using (DirectoryLease man = new DirectoryLease(selected.Child("man"),true,true)) {
            string[] names={"completions/kuru.bash","completions/_kuru","completions/kuru.fish","completions/kuru.ps1","man/kuru.1"};
            foreach (string name in names) {
                byte[] bytes; Require(files.TryGetValue(name,out bytes) && bytes.Length > 0 && bytes.Length <= 512*1024, "shell-support member is missing or oversized");
                bool manual=name.StartsWith("man/",StringComparison.Ordinal);
                DirectoryLease directory=manual?man:completions;
                string path=directory.Child(name.Substring(name.IndexOf('/')+1));
                directory.Verify();
                if (Exists(path)) {
                    using (FileLease old = new FileLease(path,true,false,3)) Require(ReadBytes(old,512*1024).Length == bytes.Length && FileHash(old) == Hash(bytes), "retained shell-support member differs from verified archive");
                } else {
                    using (FileLease write = new FileLease(path,true,true,4)) { write.Stream.Write(bytes,0,bytes.Length); write.Stream.Flush(true); }
                    using (FileLease checkedFile = new FileLease(path,true,false,3)) Require(checkedFile.Stream.Length == bytes.Length && FileHash(checkedFile) == Hash(bytes), "shell-support publication did not settle");
                }
                directory.Verify();
            }
            ExactChildren(selected,new string[]{"completions","man"});
            ExactChildren(completions,new string[]{"kuru.bash","_kuru","kuru.fish","kuru.ps1"});
            ExactChildren(man,new string[]{"kuru.1"});
            install.Verify();
        }
    }
    // Validates a PE32+ executable header (never a DLL) and returns its machine.
    public static ushort ImageMachine(byte[] value) {
        Require(value.Length >= 64 && value[0] == 'M' && value[1] == 'Z', "release executable is not PE");
        int offset = checked((int)U32(value,60));
        Require(offset >= 64 && offset <= value.Length - 26 && U32(value,offset) == 0x00004550 && (U16(value,offset+22) & 2) != 0 && (U16(value,offset+22) & 0x2000) == 0 && U16(value,offset+24) == 0x20b, "release executable must be a PE32+ executable, not a DLL");
        int optional = U16(value,offset+20), sections = U16(value,offset+6);
        Require(optional >= 112 && sections > 0 && sections <= 96 && (long)offset + 24 + optional + sections * 40 <= value.Length, "PE header bounds are invalid");
        return U16(value,offset+4);
    }
    // Reads only a bounded header prefix from the already verified, held file.
    public static ushort ImageMachine(FileLease file) {
        int length = (int)Math.Min(file.Stream.Length, 65536L); byte[] header = new byte[length];
        file.Stream.Position = 0; int read = 0;
        while (read < length) { int count = file.Stream.Read(header, read, length - read); Require(count > 0, "executable header is truncated"); read += count; }
        return ImageMachine(header);
    }
    public static void Pe(byte[] value, ushort machine) {
        Require(ImageMachine(value) == machine, "release executable must be an " + MachineName(machine) + " PE32+ executable for " + MachineTarget(machine) + ", not a DLL or another machine");
    }
    // Stock PowerShell displays only the outer exception. Use the code saved
    // at the move, before the identity checks can change the last error.
    static IOException MoveError(string outcome, int error) {
        Win32Exception cause = new Win32Exception(error);
        return new IOException(outcome + " (MoveFileExW error " + error + ": " + cause.Message + ")", cause);
    }
    public static void Publish(DirectoryLease stage, DirectoryLease parent, byte[] bytes) { Publish(stage,parent,bytes,null); }
    // Explicit callback seam for the native post-move fault fixture. The public
    // bootstrap route never supplies a callback or reads an environment switch.
    public static void Publish(DirectoryLease stage, DirectoryLease parent, byte[] bytes, Action afterMove) {
        stage.Verify(); parent.Verify(); string source = stage.Child("kuru.exe"), target = parent.Child("kuru.exe");
        using (FileLease write = new FileLease(source,true,true,1)) { write.Stream.Write(bytes,0,bytes.Length); write.Stream.Flush(true); }
        using (FileLease candidate = new FileLease(source,true,false,3)) {
            Require(FileHash(candidate) == Hash(bytes), "staged executable changed"); byte[] previous = null;
            if (Exists(target)) using (FileLease old = new FileLease(target,false,false,3)) { previous = old.Id; }
            stage.Verify(); parent.Verify();
            stage.PublicationUncertain = true;
            bool moved = MoveFileExW(Extended(source),Extended(target),9); int error = Marshal.GetLastWin32Error();
            if (moved && afterMove != null) afterMove();
            if (Exists(target)) using (FileLease installed = new FileLease(target,false,false,3)) {
                if (Equal(installed.Id,candidate.Id) && FileHash(installed) == Hash(bytes)) {
                    if (!moved) throw MoveError("new bytes are installed but durable completion is uncertain",error);
                    stage.PublicationUncertain = false;
                    return;
                }
                if (!moved && Equal(installed.Id,previous)) { stage.PublicationUncertain=false; throw MoveError("publication failed; existing executable unchanged",error); }
            }
            if (!moved && previous == null && !Exists(target) && Exists(source)) {
                using (FileLease unchanged = new FileLease(source,true,false,3)) {
                    if(Equal(unchanged.Id,candidate.Id)) { stage.PublicationUncertain=false; throw MoveError("publication failed; installation remains absent",error); }
                }
            }
            const string uncertain = "publication could not be reconciled; inspect the retained installation and stage";
            if (!moved) throw MoveError(uncertain,error);
            throw new IOException(uncertain);
        }
    }
    public static void RemoveStage(DirectoryLease stage) {
        stage.Verify(); string path = stage.Path;
        Require(!stage.PublicationUncertain, "publication is uncertain; checked stage retained at " + path);
        // Only the one known candidate can be deleted. Unknown entries retain
        // the stage and fail closed instead of recursive wildcard deletion.
        string candidate = stage.Child("kuru.exe");
        if (Exists(candidate)) using (FileLease file = new FileLease(candidate,true,false,3)) {
            byte[] identity = file.Id;
            using (FileLease check = new FileLease(candidate,true,false,3)) Require(Equal(identity,check.Id), "stage candidate identity changed");
            if (!DeleteFileW(Extended(candidate))) throw Error("cannot remove checked stage candidate");
        }
        stage.Dispose(); if (!RemoveDirectoryW(Extended(path))) throw Error("private stage retained after cleanup failure");
    }
    public static void RetireReceipt(DirectoryLease directory) {
        directory.Verify(); string path = directory.Child("receipt.json");
        using (FileLease held = new FileLease(path,true,false,3)) {
            using (FileLease check = new FileLease(path,true,false,3)) Require(Equal(held.Id,check.Id), "receipt identity changed before retirement");
            if (!DeleteFileW(Extended(path))) throw Error("cannot retire completed update receipt");
        }
        Require(!Exists(path), "completed receipt deletion remains uncertain"); directory.Verify();
    }
    public static string Quote(string argument) {
        StringBuilder output = new StringBuilder("\""); int slashes = 0;
        foreach (char value in argument) { if (value == '\\') { slashes++; continue; } if (value == '"') { output.Append('\\',slashes*2+1); output.Append(value); } else { output.Append('\\',slashes); output.Append(value); } slashes=0; }
        output.Append('\\',slashes*2); output.Append('"'); return output.ToString();
    }
    public static void Recover(string helper, string request, string directory) {
        ProcessStartInfo info = new ProcessStartInfo(helper,"--internal-update-helper " + Quote(request));
        info.UseShellExecute = false; info.WorkingDirectory = directory; info.EnvironmentVariables.Clear();
        string system = Environment.GetFolderPath(Environment.SpecialFolder.System);
        info.EnvironmentVariables["SystemRoot"] = System.IO.Directory.GetParent(system).FullName;
        info.EnvironmentVariables["PATH"] = system;
        string profile = Environment.GetEnvironmentVariable("LLVM_PROFILE_FILE"); if (profile != null) info.EnvironmentVariables["LLVM_PROFILE_FILE"] = profile;
        // This is verified current trusted recovery code with its own bounded
        // lease/cleanup lifecycle. It must survive creator loss; no candidate or
        // arbitrary command reaches this one deliberately unowned launch.
        using (Process child = Process.Start(info)) {
            child.WaitForExit();
            Require(child.ExitCode == 0, "trusted update recovery failed; receipt retained");
        }
    }
}
}
'@
}
if ($PSBoundParameters.ContainsKey('Verbose') -and [bool]$PSBoundParameters['Verbose']) {
    [Console]::Error.WriteLine('Kuru bootstrap direct checkpoint: native bridge ready')
    [Console]::Error.Flush()
}
Write-Verbose 'Kuru bootstrap phase: native bridge ready'

function Read-KuruReceipt($State, $Parent) {
    $receiptPath = $State.Child('receipt.json')
    if (-not [Kuru.Bootstrap.NativeV2]::Exists($receiptPath)) { return $null }
    $file = [Kuru.Bootstrap.NativeV2+FileLease]::new($receiptPath, $true, $false, 3)
    try {
        $bytes = [Kuru.Bootstrap.NativeV2]::ReadBytes($file, 65536)
        $text = [Text.UTF8Encoding]::new($false, $true).GetString($bytes)
        $receipt = $text | ConvertFrom-Json
    } finally { $file.Dispose() }
    $allowed = @('schema_version','operation','parent','parent_identity','installed','displaced','candidate','backup','original','replacement','rollback','helper','helper_image','restored','phase')
    foreach ($property in $receipt.PSObject.Properties.Name) { if ($property -notin $allowed) { throw 'Unknown update receipt field.' } }
    $operation = [Guid]::Empty
    if ($receipt.schema_version -ne 1 -or -not [Guid]::TryParseExact($receipt.operation, 'D', [ref]$operation) -or
        $receipt.installed -cne 'kuru.exe' -or $receipt.displaced -cne ".kuru-old-$($receipt.operation).exe" -or
        $receipt.candidate -cne "candidate-$($receipt.operation).exe" -or $receipt.backup -cne "backup-$($receipt.operation).exe" -or
        -not [String]::Equals([Kuru.Bootstrap.NativeV2]::PathName($receipt.parent), $Parent.Path, [StringComparison]::OrdinalIgnoreCase) -or
        -not [Kuru.Bootstrap.NativeV2]::Equal([byte[]]$receipt.parent_identity, $Parent.Id) -or
        $receipt.phase -cnotin @('prepared','old_moved','published','rolled_back','cleanup_pending','complete')) { throw 'Update receipt identity or schema is invalid.' }
    # A local build and its recovery copies can exceed the release ceiling.
    $roles = @('original', 'replacement', 'rollback', 'helper_image')
    if ($receipt.PSObject.Properties.Name -contains 'restored' -and $null -ne $receipt.restored) { $roles += 'restored' }
    foreach ($role in $roles) {
        $image = $receipt.$role
        $limit = if ($role -ceq 'replacement') { [Kuru.Bootstrap.NativeV2]::Limit } else { [Kuru.Bootstrap.NativeV2]::LocalImageLimit }
        if ($image.identity.Count -ne 24 -or $image.sha256 -cnotmatch '^[0-9a-f]{64}$' -or
            ($image.bytes -isnot [int] -and $image.bytes -isnot [long]) -or
            $image.bytes -le 0 -or $image.bytes -gt $limit) { throw 'Update image record is invalid.' }
        foreach ($property in $image.PSObject.Properties.Name) { if ($property -notin @('identity','sha256','bytes')) { throw 'Unknown update image field.' } }
    }
    return $receipt
}

$parent = $null; $state = $null; $lease = $null; $stage = $null
try {
    if ([Environment]::OSVersion.Platform -ne [PlatformID]::Win32NT -or -not [Environment]::Is64BitProcess) { throw 'Use 64-bit Windows PowerShell 5.1 on Windows x64 or Windows 11 on Arm64.' }
    # The operating system reports the native machine. Architecture environment
    # variables describe an emulated or WOW64 process's view and are ignored.
    $nativeTarget = [Kuru.Bootstrap.NativeV2]::MachineTarget([Kuru.Bootstrap.NativeV2]::NativeMachine())
    if (-not $Target) { $Target = $nativeTarget }
    if ($Target -cne $nativeTarget) { throw "Requested target $Target does not match the native machine target $nativeTarget; nothing was downloaded or installed." }
    $machine = [Kuru.Bootstrap.NativeV2]::TargetMachine($Target)
    if (-not $InstallDir) { $InstallDir = $env:KURU_INSTALL_DIR }
    if (-not $InstallDir) {
        if (-not $env:LOCALAPPDATA) { throw 'Provide -InstallDir when LOCALAPPDATA is unset.' }
        $InstallDir = Join-Path $env:LOCALAPPDATA 'Programs/kuru/bin'
    }
    $parent = [Kuru.Bootstrap.NativeV2+DirectoryLease]::new($InstallDir, $true, $false)
    $state = [Kuru.Bootstrap.NativeV2+DirectoryLease]::new($parent.Child('.kuru-update'), $true, $true)
    $lease = [Kuru.Bootstrap.NativeV2]::Lock($state)
    Write-Verbose 'Kuru bootstrap phase: installation state locked'
    $receipt = Read-KuruReceipt $state $parent
    if ($null -ne $receipt -and $receipt.phase -cnotin @('complete','rolled_back')) {
        $helperPath = [Kuru.Bootstrap.NativeV2]::RecordedLaunchPath($receipt.helper)
        # The helper keeps the target of the executable that recorded it (an
        # emulated x64 kuru.exe on Arm64 records an x64 helper), independent of
        # the native target selected for installation.
        $helperTarget = $null
        foreach ($windowsTarget in [Kuru.Bootstrap.NativeV2]::WindowsTargets()) {
            if ([IO.Path]::GetFileName($helperPath) -ceq "$windowsTarget-$($receipt.helper_image.sha256).exe") { $helperTarget = $windowsTarget }
        }
        if ($null -eq $helperTarget -or
            $receipt.helper_image.sha256 -cne $receipt.original.sha256 -or $receipt.helper_image.bytes -ne $receipt.original.bytes) { throw 'Receipt does not name a trusted original helper.' }
        $helperParent = [Kuru.Bootstrap.NativeV2+DirectoryLease]::new([IO.Path]::GetDirectoryName($helperPath), $false, $true)
        $helper = $null
        try {
            $helper = [Kuru.Bootstrap.NativeV2+FileLease]::new($helperPath, $true, $false, 3)
            if (-not [Kuru.Bootstrap.NativeV2]::Equal($helper.Id, [byte[]]$receipt.helper_image.identity) -or $helper.Stream.Length -ne $receipt.helper_image.bytes -or [Kuru.Bootstrap.NativeV2]::FileHash($helper) -cne $receipt.helper_image.sha256) { throw 'Trusted helper identity or checksum changed; refusing execution.' }
            if ([Kuru.Bootstrap.NativeV2]::MachineTarget([Kuru.Bootstrap.NativeV2]::ImageMachine($helper)) -cne $helperTarget) { throw 'Recorded helper name and executable machine disagree; refusing execution.' }
            $request = @{ recovery = $parent.Path } | ConvertTo-Json -Compress
            $lease.Dispose(); $lease = $null
            [Kuru.Bootstrap.NativeV2]::Recover($helperPath, $request, $parent.Path)
        } finally { if ($null -ne $helper) { $helper.Dispose() }; $helperParent.Dispose() }
        $lease = [Kuru.Bootstrap.NativeV2]::Lock($state)
        $receipt = Read-KuruReceipt $state $parent
        if ($null -eq $receipt -or $receipt.phase -cnotin @('complete','rolled_back')) { throw 'Update recovery remains unresolved; installation was not attempted.' }
    }
    if ($null -ne $receipt) {
        $expected = if ($receipt.phase -ceq 'complete') { $receipt.replacement } elseif ($receipt.PSObject.Properties.Name -contains 'restored' -and $null -ne $receipt.restored) { $receipt.restored } else { $receipt.original }
        $installed = [Kuru.Bootstrap.NativeV2+FileLease]::new($parent.Child('kuru.exe'), $false, $false, 3)
        try {
            if (-not [Kuru.Bootstrap.NativeV2]::Equal($installed.Id, [byte[]]$expected.identity) -or $installed.Stream.Length -ne $expected.bytes -or [Kuru.Bootstrap.NativeV2]::FileHash($installed) -cne $expected.sha256) { throw 'Recovered executable does not match the recorded installed image.' }
        } finally { $installed.Dispose() }
        # A fresh install will change the verified identity. Recovery alone
        # also retires a completed receipt whose helper older updaters reject.
        if (-not $Recover -or ($receipt.phase -ceq 'complete' -and $receipt.helper_image.bytes -gt [Kuru.Bootstrap.NativeV2]::LegacyHelperLimit)) {
            [Kuru.Bootstrap.NativeV2]::RetireReceipt($state)
        }
    }
    if ($Recover) {
        Write-Output "Recovery complete for $($parent.Path)."
    } else {
        if ($Version -and $Version.StartsWith('v')) { $Version = $Version.Substring(1) }
        if ($Version -and $Version -cnotmatch '^[0-9]+\.[0-9]+\.[0-9]+(-[a-zA-Z0-9.-]+)?$') { throw 'Version must be an explicit semantic version.' }
        if (-not $ReleaseBase) { $ReleaseBase = $env:KURU_RELEASE_BASE }
        $defaultBase = -not $ReleaseBase
        if ($defaultBase) {
            if ($Version) { $ReleaseBase = "https://github.com/replygirl/kuru/releases/download/v$Version" }
            else { $ReleaseBase = 'https://github.com/replygirl/kuru/releases/latest/download' }
        } elseif (-not $Version) { throw 'A custom release base requires -Version.' }
        if ($ReleaseBase -match '^[a-zA-Z][a-zA-Z0-9+.-]*://') {
            $uri = [Uri]$ReleaseBase
            if ($uri.Scheme -ne 'https' -or $uri.UserInfo -or $uri.Query -or $uri.Fragment -or $ReleaseBase -match '[\s\\]') { throw 'Release base must be HTTPS without credentials, whitespace, a query or fragment.' }
            [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        } else { $ReleaseBase = [Kuru.Bootstrap.NativeV2]::PathName($ReleaseBase) }
        Write-Verbose 'Kuru bootstrap phase: loading release manifest'
        $manifestBytes = [Kuru.Bootstrap.NativeV2]::Fetch($ReleaseBase, 'SHA256SUMS', 65536)
        $manifest = [Text.UTF8Encoding]::new($false, $true).GetString($manifestBytes)
        if ($manifest.Contains([string][char]0)) { throw 'Checksum manifest contains NUL.' }
        $chosen = @()
        foreach ($line in ($manifest -split "`n")) {
            $line = $line.TrimEnd("`r")
            if (-not $line) { continue }
            if ($line -cnotmatch '^([0-9a-fA-F]{64}) [ *]([^\s]+)$') { throw 'Malformed checksum manifest.' }
            $hash = $Matches[1].ToLowerInvariant(); $name = $Matches[2]
            $pattern = '^kuru-([0-9]+\.[0-9]+\.[0-9]+(?:-[a-zA-Z0-9.-]+)?)-' + [regex]::Escape($Target) + '\.zip$'
            if ($name -cmatch $pattern) {
                $selected = $Matches[1]
                if (-not $Version -or $Version -ceq $selected) { $chosen += @{ version=$selected; name=$name; hash=$hash } }
            }
        }
        if ($chosen.Count -eq 0) {
            # A release that predates this target publishes no archive for it.
            if ($Version) { throw "Release v$Version publishes no $Target archive; nothing was installed." }
            throw "The latest release publishes no $Target archive; nothing was installed."
        }
        if ($chosen.Count -ne 1) { throw 'Checksum manifest must name the release archive exactly once.' }
        $Version = $chosen[0].version
        if ($defaultBase) { $ReleaseBase = "https://github.com/replygirl/kuru/releases/download/v$Version" }
        Write-Verbose 'Kuru bootstrap phase: loading release archive'
        $archive = [Kuru.Bootstrap.NativeV2]::Fetch($ReleaseBase, $chosen[0].name, [Kuru.Bootstrap.NativeV2]::Limit)
        if ([Kuru.Bootstrap.NativeV2]::Hash($archive) -cne $chosen[0].hash) { throw 'Release archive checksum mismatch; existing executable unchanged.' }
        Write-Verbose 'Kuru bootstrap phase: release archive verified'
        Write-Output 'Verifying Kuru release archive.'
        $core = [Kuru.Bootstrap.NativeV2]::Members($archive, $false, $machine)
        $payload = $core['kuru.exe']
        $requiresSupport = [Kuru.Bootstrap.NativeV2]::RequiresSupport($core['README.md'])
        if ($requiresSupport) {
            $supportName = "kuru-$Version-$Target-shell-support.zip"
            $supportMatches = @()
            foreach ($line in ($manifest -split "`n")) {
                $line = $line.TrimEnd("`r")
                if (-not $line) { continue }
                if ($line -cnotmatch '^([0-9a-fA-F]{64}) [ *]([^\s]+)$') { throw 'Malformed checksum manifest.' }
                if ($Matches[2] -ceq $supportName) { $supportMatches += $Matches[1].ToLowerInvariant() }
            }
            if ($supportMatches.Count -ne 1) { throw 'Checksum manifest must name the paired shell-support archive exactly once; existing executable unchanged.' }
            $supportArchive = [Kuru.Bootstrap.NativeV2]::Fetch($ReleaseBase, $supportName, 4 * 1024 * 1024)
            if ([Kuru.Bootstrap.NativeV2]::Hash($supportArchive) -cne $supportMatches[0]) { throw 'Shell-support archive checksum mismatch; existing executable unchanged.' }
            $supportFiles = [Kuru.Bootstrap.NativeV2]::Members($supportArchive, $true, $machine)
            [Kuru.Bootstrap.NativeV2]::PublishSupport($parent, $Version, $Target, $supportFiles)
        }
        Write-Verbose 'Kuru bootstrap phase: release archive validated'
        $stage = [Kuru.Bootstrap.NativeV2+DirectoryLease]::new($parent.Child(".kuru-install-$([Guid]::NewGuid().ToString('D'))"), $true, $true)
        Write-Verbose 'Kuru bootstrap phase: installation stage opened'
        Write-Verbose 'Kuru bootstrap phase: publication starting'
        [Kuru.Bootstrap.NativeV2]::Publish($stage, $parent, $payload)
        Write-Verbose 'Kuru bootstrap phase: installation published'
        Write-Output "Installed Kuru $Version at $($parent.Child('kuru.exe')); add $($parent.Path) to PATH."
    }
} finally {
    try {
        if ($null -ne $stage) {
            if ($stage.PublicationUncertain) { Write-Warning "Publication is uncertain; checked stage retained at $($stage.Path)." }
            else { [Kuru.Bootstrap.NativeV2]::RemoveStage($stage) }
        }
    }
    finally {
        if ($null -ne $stage) { $stage.Dispose() }
        if ($null -ne $lease) { $lease.Dispose() }
        if ($null -ne $state) { $state.Dispose() }
        if ($null -ne $parent) { $parent.Dispose() }
    }
    Write-Verbose 'Kuru bootstrap phase: cleanup complete'
}
