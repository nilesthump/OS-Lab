using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Data;
using System.Drawing;
using System.Linq;
using System.Text;
using System.Threading.Tasks;
using System.Threading;
using System.Windows.Forms;
using ElevatorSchedule.Models;
using ElevatorSchedule.Controllers;


namespace ElevatorSchedule.Forms
{
    public partial class ElevatorInnerForm : Form
    {
        private Button buttonCurrentElevator;
        private Elevator currentElevator;
        private CancellationTokenSource closeDoorTokenSource;
        private CancellationTokenSource updateTaskTokenSource;
        public ElevatorInnerForm()
        {
            InitializeComponent();

            buttonCurrentElevator = buttonElevatorNo1;
            buttonCurrentElevator.Enabled = false;
            buttonCurrentElevator.BackColor = Color.Aqua;
            ///
            /// default elevator = elevator 1
            ///
            currentElevator = ElevatorController.elevators[0];

            updateTaskTokenSource = new CancellationTokenSource();

            LoadFromElevator();

            Task.Run(() => UpdateWhenChange(updateTaskTokenSource.Token), updateTaskTokenSource.Token);
            FormClosing += (s, e) => updateTaskTokenSource.Cancel();
        }

        public async Task UpdateWhenChange(CancellationToken token)
        {
            while (!token.IsCancellationRequested)
            {
                WaitHandle.WaitAny(new WaitHandle[]
                    {
                        token.WaitHandle,
                        ElevatorController.autoResetEventIn
                    });
                if (token.IsCancellationRequested)
                {
                    break;
                }
                LoadFromElevator();
            }
        }

        public async Task LoadFromElevator()
        {
            if (currentElevator.ElevatorDoorStatus == DoorStatus.Open)
            {
                pictureElevatorStatusBox.Load("/ElevatorSchedule/ElevatorSchedule/Resources/ElevatorInnerOpen.jpg");
            }
            else
            {
                pictureElevatorStatusBox.Load("/ElevatorSchedule/ElevatorSchedule/Resources/ElevatorInnerClose.jpg");
            }
            labelFloor.Text = (currentElevator.IsFatal ? "⚠" : "")
                + currentElevator.CurrentFloor.ToString()
                + (currentElevator.ElevatorStatus == Status.Up ? "▲"
                : currentElevator.ElevatorStatus == Status.Down ? "▼" : "");

            if (currentElevator.IsFatal)
            {
                buttonFatal.Enabled = false;
                buttonFatal.BackColor = Color.IndianRed;
            }
            else 
            {
                buttonFatal.Enabled = true;
                buttonFatal.BackColor = Color.White;
            }

            #region 加载电梯按钮状态
            if (currentElevator.InternalUpStairs.Contains(1)
                || currentElevator.InternalDownStairs.Contains(1))
            {
                buttonFloor1.BackColor = Color.Orange;
            }
            else
            {
                buttonFloor1.BackColor = Color.White;
            }

            if (currentElevator.InternalUpStairs.Contains(2)
                || currentElevator.InternalDownStairs.Contains(2))
            {
                buttonFloor2.BackColor = Color.Orange;
            }
            else
            {
                buttonFloor2.BackColor = Color.White;
            }

            if (currentElevator.InternalUpStairs.Contains(3) 
                || currentElevator.InternalDownStairs.Contains(3))
            {
                buttonFloor3.BackColor = Color.Orange;
            }
            else
            {
                buttonFloor3.BackColor = Color.White;
            }

            if (currentElevator.InternalUpStairs.Contains(4)
                || currentElevator.InternalDownStairs.Contains(4))
            {
                buttonFloor4.BackColor = Color.Orange;
            }
            else
            {
                buttonFloor4.BackColor = Color.White;
            }

            if (currentElevator.InternalUpStairs.Contains(5)
                || currentElevator.InternalDownStairs.Contains(5))
            {
                buttonFloor5.BackColor = Color.Orange;
            }
            else
            {
                buttonFloor5.BackColor = Color.White;
            }

            if(currentElevator.InternalUpStairs.Contains(6)
                || currentElevator.InternalDownStairs.Contains(6))
            {
                buttonFloor6.BackColor = Color.Orange;
            }
            else
            {
                buttonFloor6.BackColor = Color.White;
            }

            if(currentElevator.InternalUpStairs.Contains(7)
                || currentElevator.InternalDownStairs.Contains(7))
            {
                buttonFloor7.BackColor = Color.Orange;
            }
            else
            {
                buttonFloor7.BackColor = Color.White;
            }

            if (currentElevator.InternalUpStairs.Contains(8)
                || currentElevator.InternalDownStairs.Contains(8))
            {
                buttonFloor8.BackColor = Color.Orange;
            }
            else
            {
                buttonFloor8.BackColor = Color.White;
            }

            if (currentElevator.InternalUpStairs.Contains(9)
                || currentElevator.InternalDownStairs.Contains(9))
            {
                buttonFloor9.BackColor = Color.Orange;
            }
            else
            {
                buttonFloor9.BackColor = Color.White;
            }

            if (currentElevator.InternalUpStairs.Contains(10)
                || currentElevator.InternalDownStairs.Contains(10))
            {
                buttonFloor10.BackColor = Color.Orange;
            }
            else
            {
                buttonFloor10.BackColor = Color.White;
            }

            if(currentElevator.InternalUpStairs.Contains(11)
                || currentElevator.InternalDownStairs.Contains(11))
            {
                buttonFloor11.BackColor = Color.Orange;
            }
            else
            {
                buttonFloor11.BackColor = Color.White;
            }

            if (currentElevator.InternalUpStairs.Contains(12)
                || currentElevator.InternalDownStairs.Contains(12))
            {
                buttonFloor12.BackColor = Color.Orange;
            }
            else
            {
                buttonFloor12.BackColor = Color.White;
            }

            if (currentElevator.InternalUpStairs.Contains(13)
                || currentElevator.InternalDownStairs.Contains(13))
            {
                buttonFloor13.BackColor = Color.Orange;
            }
            else
            {
                buttonFloor13.BackColor = Color.White;
            }

            if (currentElevator.InternalUpStairs.Contains(14)
                || currentElevator.InternalDownStairs.Contains(14))
            {
                buttonFloor14.BackColor = Color.Orange;
            }
            else
            {
                buttonFloor14.BackColor = Color.White;
            }

            if (currentElevator.InternalUpStairs.Contains(15)
                || currentElevator.InternalDownStairs.Contains(15))
            {
                buttonFloor15.BackColor = Color.Orange;
            }
            else
            {
                buttonFloor15.BackColor = Color.White;
            }

            if (currentElevator.InternalUpStairs.Contains(16)
                || currentElevator.InternalDownStairs.Contains(16))
            {
                buttonFloor16.BackColor = Color.Orange;
            }
            else
            {
                buttonFloor16.BackColor = Color.White;
            }

            if (currentElevator.InternalUpStairs.Contains(17)
                || currentElevator.InternalDownStairs.Contains(17))
            {
                buttonFloor17.BackColor = Color.Orange;
            }
            else
            {
                buttonFloor17.BackColor = Color.White;
            }

            if (currentElevator.InternalUpStairs.Contains(18)
                || currentElevator.InternalDownStairs.Contains(18))
            {
                buttonFloor18.BackColor = Color.Orange;
            }
            else
            {
                buttonFloor18.BackColor = Color.White;
            }

            if (currentElevator.InternalUpStairs.Contains(19)
                || currentElevator.InternalDownStairs.Contains(19))
            {
                buttonFloor19.BackColor = Color.Orange;
            }
            else
            {
                buttonFloor19.BackColor = Color.White;
            }

            if (currentElevator.InternalUpStairs.Contains(20)
                || currentElevator.InternalDownStairs.Contains(20))
            {
                buttonFloor20.BackColor = Color.Orange;
            }
            else
            {
                buttonFloor20.BackColor = Color.White;
            }
            #endregion
        }

        private void buttonElevatorNo1_Click(object sender, EventArgs e)
        {
            buttonCurrentElevator.Enabled = true;
            buttonCurrentElevator.BackColor = Color.White;

            buttonCurrentElevator = buttonElevatorNo1;
            buttonCurrentElevator.Enabled = false;
            buttonCurrentElevator.BackColor = Color.Aqua;

            currentElevator = ElevatorController.elevators[0];
            Task.Run(LoadFromElevator);
        }

        private void buttonElevatorNo2_Click(object sender, EventArgs e)
        {
            buttonCurrentElevator.Enabled = true;
            buttonCurrentElevator.BackColor = Color.White;

            buttonCurrentElevator = buttonElevatorNo2;
            buttonCurrentElevator.Enabled = false;
            buttonCurrentElevator.BackColor = Color.Aqua;

            currentElevator = ElevatorController.elevators[1];
            Task.Run(LoadFromElevator);
        }

        private void buttonElevatorNo3_Click(object sender, EventArgs e)
        {
            buttonCurrentElevator.Enabled = true;
            buttonCurrentElevator.BackColor = Color.White;

            buttonCurrentElevator = buttonElevatorNo3;
            buttonCurrentElevator.Enabled = false;
            buttonCurrentElevator.BackColor = Color.Aqua;

            currentElevator = ElevatorController.elevators[2];
            Task.Run(LoadFromElevator);
        }

        private void buttonElevatorNo4_Click(object sender, EventArgs e)
        {
            buttonCurrentElevator.Enabled = true;
            buttonCurrentElevator.BackColor = Color.White;

            buttonCurrentElevator = buttonElevatorNo4;
            buttonCurrentElevator.Enabled = false;
            buttonCurrentElevator.BackColor = Color.Aqua;

            currentElevator = ElevatorController.elevators[3];
            Task.Run(LoadFromElevator);
        }

        private void buttonElevatorNo5_Click(object sender, EventArgs e)
        {
            buttonCurrentElevator.Enabled = true;
            buttonCurrentElevator.BackColor = Color.White;

            buttonCurrentElevator = buttonElevatorNo5;
            buttonCurrentElevator.Enabled = false;
            buttonCurrentElevator.BackColor = Color.Aqua;

            currentElevator = ElevatorController.elevators[4];
            Task.Run(LoadFromElevator);
        }

        private void buttonFloor1_Click(object sender, EventArgs e)
        {
            if (buttonFloor1.BackColor == Color.White
                && currentElevator.ChangeInternalRequest(1))
            {
                buttonFloor1.BackColor = Color.Orange;
            }
            else
            {
                buttonFloor1.BackColor = Color.White;
                currentElevator.ChangeInternalRequest(1);
            }
        }

        private void buttonFloor2_Click(object sender, EventArgs e)
        {
            if (buttonFloor2.BackColor == Color.White
                && currentElevator.ChangeInternalRequest(2))
            {
                buttonFloor2.BackColor = Color.Orange;
            }
            else
            {
                buttonFloor2.BackColor = Color.White;
                currentElevator.ChangeInternalRequest(2);
            }
        }

        private void buttonFloor3_Click(object sender, EventArgs e)
        {
            if (buttonFloor3.BackColor == Color.White
                && currentElevator.ChangeInternalRequest(3))
            {
                buttonFloor3.BackColor = Color.Orange;
            }
            else
            {
                buttonFloor3.BackColor = Color.White;
                currentElevator.ChangeInternalRequest(3);
            }
        }

        private void buttonFloor4_Click(object sender, EventArgs e)
        {
            if (buttonFloor4.BackColor == Color.White
                && currentElevator.ChangeInternalRequest(4))
            {
                buttonFloor4.BackColor = Color.Orange;
            }
            else
            {
                buttonFloor4.BackColor = Color.White;
                currentElevator.ChangeInternalRequest(4);
            }
        }

        private void buttonFloor5_Click(object sender, EventArgs e)
        {
            if (buttonFloor5.BackColor == Color.White
                && currentElevator.ChangeInternalRequest(5))
            {
                buttonFloor5.BackColor = Color.Orange;
            }
            else
            {
                buttonFloor5.BackColor = Color.White;
                currentElevator.ChangeInternalRequest(5);
            }
        }

        private void buttonFloor6_Click(object sender, EventArgs e)
        {
            if (buttonFloor6.BackColor == Color.White
                && currentElevator.ChangeInternalRequest(6))
            {
                buttonFloor6.BackColor = Color.Orange;
            }
            else
            {
                buttonFloor6.BackColor = Color.White;
                currentElevator.ChangeInternalRequest(6);
            }
        }

        private void buttonFloor7_Click(object sender, EventArgs e)
        {
            if (buttonFloor7.BackColor == Color.White
                && currentElevator.ChangeInternalRequest(7))
            {
                buttonFloor7.BackColor = Color.Orange;
            }
            else
            {
                buttonFloor7.BackColor = Color.White;
                currentElevator.ChangeInternalRequest(7);
            }
        }

        private void buttonFloor8_Click(object sender, EventArgs e)
        {
            if (buttonFloor8.BackColor == Color.White
                && currentElevator.ChangeInternalRequest(8))
            {
                buttonFloor8.BackColor = Color.Orange;
            }
            else
            {
                buttonFloor8.BackColor = Color.White;
                currentElevator.ChangeInternalRequest(8);
            }
        }

        private void buttonFloor9_Click(object sender, EventArgs e)
        {
            if (buttonFloor9.BackColor == Color.White
                && currentElevator.ChangeInternalRequest(9))
            {
                buttonFloor9.BackColor = Color.Orange;
            }
            else
            {
                buttonFloor9.BackColor = Color.White;
                currentElevator.ChangeInternalRequest(9);
            }
        }

        private void buttonFloor10_Click(object sender, EventArgs e)
        {
            if (buttonFloor10.BackColor == Color.White
                && currentElevator.ChangeInternalRequest(10))
            {
                buttonFloor10.BackColor = Color.Orange;
            }
            else
            {
                buttonFloor10.BackColor = Color.White;
                currentElevator.ChangeInternalRequest(10);
            }
        }

        private void buttonFloor11_Click(object sender, EventArgs e)
        {
            if (buttonFloor11.BackColor == Color.White
                && currentElevator.ChangeInternalRequest(11))
            {
                buttonFloor11.BackColor = Color.Orange;
            }
            else
            {
                buttonFloor11.BackColor = Color.White;
                currentElevator.ChangeInternalRequest(11);
            }
        }

        private void buttonFloor12_Click(object sender, EventArgs e)
        {
            if (buttonFloor12.BackColor == Color.White
                && currentElevator.ChangeInternalRequest(12))
            {
                buttonFloor12.BackColor = Color.Orange;
            }
            else
            {
                buttonFloor12.BackColor = Color.White;
                currentElevator.ChangeInternalRequest(12);
            }
        }

        private void buttonFloor13_Click(object sender, EventArgs e)
        {
            if (buttonFloor13.BackColor == Color.White
                && currentElevator.ChangeInternalRequest(13))
            {
                buttonFloor13.BackColor = Color.Orange;
            }
            else
            {
                buttonFloor13.BackColor = Color.White;
                currentElevator.ChangeInternalRequest(13);
            }
        }

        private void buttonFloor14_Click(object sender, EventArgs e)
        {
            if (buttonFloor14.BackColor == Color.White
                && currentElevator.ChangeInternalRequest(14))
            {
                buttonFloor14.BackColor = Color.Orange;
            }
            else
            {
                buttonFloor14.BackColor = Color.White;
                currentElevator.ChangeInternalRequest(14);
            }
        }

        private void buttonFloor15_Click(object sender, EventArgs e)
        {
            if (buttonFloor15.BackColor == Color.White
                && currentElevator.ChangeInternalRequest(15))
            {
                buttonFloor15.BackColor = Color.Orange;
            }
            else
            {
                buttonFloor15.BackColor = Color.White;
                currentElevator.ChangeInternalRequest(15);
            }
        }

        private void buttonFloor16_Click(object sender, EventArgs e)
        {
            if (buttonFloor16.BackColor == Color.White
                && currentElevator.ChangeInternalRequest(16))
            {
                buttonFloor16.BackColor = Color.Orange;
            }
            else
            {
                buttonFloor16.BackColor = Color.White;
                currentElevator.ChangeInternalRequest(16);
            }
        }

        private void buttonFloor17_Click(object sender, EventArgs e)
        {
            if (buttonFloor17.BackColor == Color.White
                && currentElevator.ChangeInternalRequest(17))
            {
                buttonFloor17.BackColor = Color.Orange;
            }
            else
            {
                buttonFloor17.BackColor = Color.White;
                currentElevator.ChangeInternalRequest(17);
            }
        }

        private void buttonFloor18_Click(object sender, EventArgs e)
        {
            if (buttonFloor18.BackColor == Color.White
                && currentElevator.ChangeInternalRequest(18))
            {
                buttonFloor18.BackColor = Color.Orange;
            }
            else
            {
                buttonFloor18.BackColor = Color.White;
                currentElevator.ChangeInternalRequest(18);
            }
        }

        private void buttonFloor19_Click(object sender, EventArgs e)
        {
            if (buttonFloor19.BackColor == Color.White
                && currentElevator.ChangeInternalRequest(19))
            {
                buttonFloor19.BackColor = Color.Orange;
            }
            else
            {
                buttonFloor19.BackColor = Color.White;
                currentElevator.ChangeInternalRequest(19);
            }
        }

        private void buttonFloor20_Click(object sender, EventArgs e)
        {
            if (buttonFloor20.BackColor == Color.White
                && currentElevator.ChangeInternalRequest(20))
            {
                buttonFloor20.BackColor = Color.Orange;
            }
            else
            {
                buttonFloor20.BackColor = Color.White;
                currentElevator.ChangeInternalRequest(20);
            }
        }

        private void buttonOpen_Click(object sender, EventArgs e)
        {
            closeDoorTokenSource?.Cancel();
            closeDoorTokenSource?.Dispose();
            closeDoorTokenSource = new CancellationTokenSource();

            Task.Run(() =>
            {
                lock (currentElevator.LockObj)
                {
                    currentElevator.ElevatorDoorStatus = DoorStatus.Open;
                    ElevatorController.autoResetEventIn.Set();
                    ElevatorController.autoResetEventOut.Set();

                    const int pollInterval = 100;
                    int elapsed = 0;
                    while (elapsed < ElevatorController.delayTime)
                    {
                        if (closeDoorTokenSource.Token.IsCancellationRequested)
                            break;
                        Thread.Sleep(pollInterval);
                        elapsed += pollInterval;
                    }

                    currentElevator.ElevatorDoorStatus = DoorStatus.Closed;
                    ElevatorController.autoResetEventIn.Set();
                    ElevatorController.autoResetEventOut.Set();
                }
            });
        }

        private void buttonClose_Click(object sender, EventArgs e)
        {
            closeDoorTokenSource?.Cancel();
        }

        private void buttonFatal_Click(object sender, EventArgs e)
        {
            int index = ElevatorController.elevators.IndexOf(currentElevator);

            currentElevator.IsFatal = true;
            ElevatorController.cancellationTokenSources[index].Cancel();

            currentElevator.ReleaseAllExternalRequests();

            buttonFatal.BackColor = Color.IndianRed;
            buttonFatal.Enabled = false;

            ElevatorController.autoResetEventIn.Set();
            ElevatorController.autoResetEventOut.Set();
        }

        private void buttonRestart_Click(object sender, EventArgs e)
        {
            if (currentElevator.IsFatal)
            {
                int index = ElevatorController.elevators.IndexOf(currentElevator);

                currentElevator.IsFatal = false;

                ElevatorController.cancellationTokenSources[index]?.Dispose();
                ElevatorController.cancellationTokenSources[index] = new CancellationTokenSource();

                SystemController.elevatorWorkThreads[index] = new Thread(() =>
                currentElevator.RunAsync(ElevatorController
                    .cancellationTokenSources[index].Token));
                SystemController.elevatorWorkThreads[index].Start();

                buttonFatal.BackColor = Color.White;
                buttonFatal.Enabled = true;

                ElevatorController.autoResetEventIn.Set();
                ElevatorController.autoResetEventOut.Set();
            }
        }
    }
}
