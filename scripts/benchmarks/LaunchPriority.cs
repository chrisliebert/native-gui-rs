// Launch condition shared by run_comparison.ps1 and run_grid_comparison.ps1.
//
// Every benchmarked app is started by the harness, so it inherits the
// harness's scheduling: a process started at Idle or BelowNormal priority
// class passes that class to its children, and the memory (page) priority
// and I/O priority are inherited too. A harness started from Task Scheduler
// gets BelowNormal class and lowered memory and I/O priority by default, which
// made bare-window launches several milliseconds slower than the same exe
// started from Explorer, and by different amounts per framework. Normalize()
// puts the harness at the values an interactive launch gets (Normal class,
// memory priority 5, I/O priority Normal) before anything is launched, then
// checks that a child process really starts with them.
using System;
using System.ComponentModel;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Threading;

public static class NgrsLaunchPriority {
    const int ProcessMemoryPriority = 0;      // PROCESS_INFORMATION_CLASS
    const int ProcessIoPriority = 33;         // PROCESSINFOCLASS (ntdll)
    const uint MemoryPriorityNormal = 5;      // MEMORY_PRIORITY_NORMAL
    const int IoPriorityNormal = 2;           // IoPriorityNormal

    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool SetProcessInformation(IntPtr process, int infoClass, ref uint info, uint size);
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool GetProcessInformation(IntPtr process, int infoClass, out uint info, uint size);
    [DllImport("ntdll.dll")]
    static extern int NtSetInformationProcess(IntPtr process, int infoClass, ref int info, int size);
    [DllImport("ntdll.dll")]
    static extern int NtQueryInformationProcess(IntPtr process, int infoClass, out int info, int size, out int returned);

    static uint MemoryPriority(Process p) {
        uint value;
        return GetProcessInformation(p.Handle, ProcessMemoryPriority, out value, 4) ? value : 0;
    }

    static int IoPriority(Process p) {
        int value, returned;
        return NtQueryInformationProcess(p.Handle, ProcessIoPriority, out value, 4, out returned) == 0 ? value : -1;
    }

    static string IoName(int io) {
        switch (io) {
            case 0: return "VeryLow";
            case 1: return "Low";
            case 2: return "Normal";
            case 3: return "High";
            default: return "unknown";
        }
    }

    public static string Describe(Process p) {
        return string.Format("{0} priority class, memory priority {1}, I/O priority {2}",
            p.PriorityClass, MemoryPriority(p), IoName(IoPriority(p)));
    }

    static bool IsInteractiveDefault(Process p) {
        return p.PriorityClass == ProcessPriorityClass.Normal
            && MemoryPriority(p) == MemoryPriorityNormal
            && IoPriority(p) == IoPriorityNormal;
    }

    // Returns the launch condition a child process actually got, for the report.
    public static string Normalize() {
        Process self = Process.GetCurrentProcess();
        string before = Describe(self);
        self.PriorityClass = ProcessPriorityClass.Normal;
        uint memory = MemoryPriorityNormal;
        if (!SetProcessInformation(self.Handle, ProcessMemoryPriority, ref memory, 4)) {
            throw new Win32Exception(Marshal.GetLastWin32Error(), "SetProcessInformation(ProcessMemoryPriority)");
        }
        int io = IoPriorityNormal;
        int status = NtSetInformationProcess(self.Handle, ProcessIoPriority, ref io, 4);
        if (status != 0) {
            throw new InvalidOperationException(string.Format("NtSetInformationProcess(ProcessIoPriority) failed: 0x{0:X8}", status));
        }

        // Prove inheritance on a real child rather than trusting the rules.
        string comspec = Environment.GetEnvironmentVariable("ComSpec");
        ProcessStartInfo psi = new ProcessStartInfo(string.IsNullOrEmpty(comspec) ? "cmd.exe" : comspec, "/d /c ping -n 3 127.0.0.1 >nul");
        psi.UseShellExecute = false;
        psi.CreateNoWindow = true;
        string child;
        bool ok;
        using (Process probe = Process.Start(psi)) {
            Thread.Sleep(200);
            child = Describe(probe);
            ok = IsInteractiveDefault(probe);
            try { if (!probe.HasExited) { probe.Kill(); } probe.WaitForExit(5000); } catch (Exception) { }
        }
        if (!ok) {
            throw new InvalidOperationException("launched apps would not start at the interactive default (" + child + "); harness was " + before);
        }
        return child;
    }
}
