using ElevatorSchedule.Controllers;
using ElevatorSchedule.Forms;
using ElevatorSchedule.Models;
using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Data;
using System.Drawing;
using System.Linq;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
using System.Windows.Forms;

namespace ElevatorSchedule
{
    public partial class MainForm : Form
    {
        public MainForm()
        {
            InitializeComponent();
            ElevatorController.elevators = new List<Elevator>();
            ElevatorController.floors = new List<Floor>();
            ElevatorController.cancellationTokenSources = new List<CancellationTokenSource>();

            for (int i = 0; i < 5; ++i)
            {
                ElevatorController.elevators.Add(new Elevator(i + 1));
                ElevatorController.cancellationTokenSources.Add(new CancellationTokenSource());
                SystemController.autoResetEvents.Add(new AutoResetEvent(false));
            }

            for (int i = 0; i < Elevator.MaxFloor; ++i)
            {
                ElevatorController.floors.Add(new Floor(i + 1));
            }

            ElevatorController.autoResetEventIn = new AutoResetEvent(false);
            ElevatorController.autoResetEventOut = new AutoResetEvent(false);

            StartAllElevators();

            IsMdiContainer = true;

            FormController.elevatorInnerForm = new ElevatorInnerForm { MdiParent = this, Dock = DockStyle.Left };
            FormController.elevatorInnerForm.Show();

            FormController.elevatorOuterForm = new ElevatorOuterForm { MdiParent = this, Dock = DockStyle.Fill };
            FormController.elevatorOuterForm.Show();

            LayoutMdi(MdiLayout.TileVertical);

            Task.Run(SystemController.ProcessElevatorRequestsAsync);
        }

        private void StartAllElevators()
        {
            foreach (var elevator in ElevatorController.elevators)
            {
                Thread t = new Thread(() => elevator.RunAsync(ElevatorController
                    .cancellationTokenSources[ElevatorController.elevators.IndexOf(elevator)].Token));
                SystemController.elevatorWorkThreads.Add(t);
                t.Start();
            }
        }

        private void floorsMonitorMenuItem_Click(object sender, EventArgs e)
        {
            if (FormController.elevatorOuterForm is null || FormController.elevatorOuterForm.IsDisposed)
            {
                FormController.elevatorOuterForm = new ElevatorOuterForm { MdiParent = this };
                FormController.elevatorOuterForm.Show();
            }
            else
            {
                if (FormController.elevatorOuterForm.WindowState == FormWindowState.Minimized)
                {
                    FormController.elevatorOuterForm.WindowState = FormWindowState.Normal;
                }
                FormController.elevatorOuterForm.BringToFront();
            }
            
            LayoutMdi(MdiLayout.TileVertical);
        }

        private void elevatorsMonitorMenuItem_Click(object sender, EventArgs e)
        {
            if (FormController.elevatorInnerForm is null || FormController.elevatorInnerForm.IsDisposed)
            {
                FormController.elevatorInnerForm = new ElevatorInnerForm { MdiParent = this };
                FormController.elevatorInnerForm.Show();
            }
            else
            {
                if (FormController.elevatorInnerForm.WindowState == FormWindowState.Minimized)
                {
                    FormController.elevatorInnerForm.WindowState= FormWindowState.Normal;
                }
                FormController.elevatorInnerForm.BringToFront();
            }

            LayoutMdi(MdiLayout.TileVertical);
        }

        private void settingsMenuItem_Click(object sender, EventArgs e)
        {
            if (FormController.settingsForm is null || FormController.settingsForm.IsDisposed)
            {
                FormController.settingsForm = new SettingsForm();
            }
            FormController.settingsForm.Show();
        }
    }
}
