using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading.Tasks;
using System.Windows.Forms;
using ElevatorSchedule.Controllers;
using System.Threading;

namespace ElevatorSchedule
{
    internal static class Program
    {
        internal static AutoResetEvent closeProcessSemaphore = new AutoResetEvent(false);
        /// <summary>
        /// 应用程序的主入口点。
        /// </summary>
        [STAThread]
        static void Main()
        {
            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);
            Application.Run(new MainForm());
            closeProcessSemaphore.WaitOne();
            Thread.Sleep(1000);
            Environment.Exit(0);
        }
    }
}
