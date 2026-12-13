// FX-22 test writer (not product code): started elevated by agent.ps1 through ShellExecuteExW
// "runas". It takes no arguments. It finds its parent process, connects to the pipe named after
// that parent's PID, refuses the pipe unless its server is that parent, reads the content
// (4-byte length + bytes), and answers with what it learned. It writes nothing to hosts: the
// content is only hashed. Built on the lab with the .NET Framework csc.exe.
using System;
using System.Diagnostics;
using System.IO;
using System.IO.Pipes;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Security.Principal;
using System.Text;

static class Writer {
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool GetNamedPipeServerProcessId(IntPtr pipe, out uint pid);
    [DllImport("ntdll.dll")]
    static extern int NtQueryInformationProcess(IntPtr h, int cls, ref PBI info, int len, out int ret);
    [StructLayout(LayoutKind.Sequential)]
    struct PBI { public IntPtr R1; public IntPtr Peb; public IntPtr R2a; public IntPtr R2b; public IntPtr Pid; public IntPtr ParentPid; }

    static int ParentPid() {
        var p = new PBI(); int ret;
        NtQueryInformationProcess(Process.GetCurrentProcess().Handle, 0, ref p, Marshal.SizeOf(p), out ret);
        return p.ParentPid.ToInt32();
    }

    static int Main() {
        var log = new StringBuilder();
        var id = WindowsIdentity.GetCurrent();
        bool elevated = new WindowsPrincipal(id).IsInRole(WindowsBuiltInRole.Administrator);
        int parent = ParentPid();
        log.AppendFormat("writer pid={0} parent={1} admin_role={2} user_is_system={3} image={4}\n",
            Process.GetCurrentProcess().Id, parent, elevated, id.IsSystem, Process.GetCurrentProcess().MainModule.FileName);
        string answer;
        try {
            using (var pipe = new NamedPipeClientStream(".", "hostspd-fx22-" + parent, PipeDirection.InOut)) {
                pipe.Connect(5000);
                uint server;
                GetNamedPipeServerProcessId(pipe.SafePipeHandle.DangerousGetHandle(), out server);
                log.AppendFormat("pipe server pid={0} is_parent={1}\n", server, server == parent);
                if (server != parent) {
                    answer = "refused: pipe server is not the parent";
                } else {
                    var len = new byte[4]; pipe.Read(len, 0, 4);
                    int n = BitConverter.ToInt32(len, 0);
                    if (n < 0 || n > 1 << 20) { answer = "refused: length"; }
                    else {
                        var buf = new byte[n]; int got = 0;
                        while (got < n) { int r = pipe.Read(buf, got, n - got); if (r <= 0) break; got += r; }
                        string sha = BitConverter.ToString(SHA256.Create().ComputeHash(buf, 0, got)).Replace("-", "");
                        answer = string.Format("ok bytes={0} sha256={1} admin_role={2}", got, sha, elevated);
                    }
                    var a = Encoding.ASCII.GetBytes(answer + "\n" + log);
                    pipe.Write(BitConverter.GetBytes(a.Length), 0, 4); pipe.Write(a, 0, a.Length); pipe.Flush();
                }
            }
        } catch (Exception e) {
            answer = "error " + e.GetType().Name + ": " + e.Message;
        }
        log.AppendLine("answer " + answer);
        // A fixed report path (never one supplied by the caller), readable by the experiment.
        try { File.WriteAllText(@"C:\ProgramData\hostspd-fx22\writer-" + Process.GetCurrentProcess().Id + ".txt", log.ToString()); } catch { }
        return answer.StartsWith("ok") ? 0 : 1;
    }
}
