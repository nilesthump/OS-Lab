using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Data;
using System.Drawing;
using System.Linq;
using System.Text;
using System.Threading.Tasks;
using System.Windows.Forms;
using System.Threading;
using ElevatorSchedule.Controllers;
using ElevatorSchedule.Models;
using System.Runtime.CompilerServices;

namespace ElevatorSchedule.Forms
{
    public partial class ElevatorOuterForm : Form
    {
        private Floor currentFloor;
        private CancellationTokenSource updateTaskTokenSource;
        public ElevatorOuterForm()
        {
            InitializeComponent();

            currentFloor = ElevatorController.floors[0];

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
                        ElevatorController.autoResetEventOut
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
            labelFloor.Text = currentFloor.Id.ToString() + "F";

            labelElevator1.Text = (ElevatorController.elevators[0].IsFatal ? "⚠" : "")
                + ElevatorController.elevators[0].CurrentFloor.ToString()
                + (ElevatorController.elevators[0].ElevatorStatus == Status.Up ? "▲"
                : ElevatorController.elevators[0].ElevatorStatus == Status.Down ? "▼" : "");

            labelElevator2.Text = (ElevatorController.elevators[1].IsFatal ? "⚠" : "") 
                + ElevatorController.elevators[1].CurrentFloor.ToString()
                + (ElevatorController.elevators[1].ElevatorStatus == Status.Up ? "▲"
                : ElevatorController.elevators[1].ElevatorStatus == Status.Down ? "▼" : "");

            labelElevator3.Text = (ElevatorController.elevators[2].IsFatal ? "⚠" : "") 
                + ElevatorController.elevators[2].CurrentFloor.ToString()
                + (ElevatorController.elevators[2].ElevatorStatus == Status.Up ? "▲"
                : ElevatorController.elevators[2].ElevatorStatus == Status.Down ? "▼" : "");

            labelElevator4.Text = (ElevatorController.elevators[3].IsFatal ? "⚠" : "") 
                + ElevatorController.elevators[3].CurrentFloor.ToString()
                + (ElevatorController.elevators[3].ElevatorStatus == Status.Up ? "▲"
                : ElevatorController.elevators[3].ElevatorStatus == Status.Down ? "▼" : "");

            labelElevator5.Text = (ElevatorController.elevators[4].IsFatal ? "⚠" : "") 
                + ElevatorController.elevators[4].CurrentFloor.ToString()
                + (ElevatorController.elevators[4].ElevatorStatus == Status.Up ? "▲"
                : ElevatorController.elevators[4].ElevatorStatus == Status.Down ? "▼" : "");

            #region 加载电梯门状态图片
            if (ElevatorController.elevators[0].ElevatorDoorStatus == DoorStatus.Open
                && ElevatorController.elevators[0].CurrentFloor == currentFloor.Id)
            {
                pictureElevator1Box.Load("/ElevatorSchedule/ElevatorSchedule/Resources/ElevatorOuterOpen.jpg");
            }
            else
            {
                pictureElevator1Box.Load("/ElevatorSchedule/ElevatorSchedule/Resources/ElevatorOuterClose.jpg");
            }
            if (ElevatorController.elevators[1].ElevatorDoorStatus == DoorStatus.Open
                && ElevatorController.elevators[1].CurrentFloor == currentFloor.Id)
            {
                pictureElevator2Box.Load("/ElevatorSchedule/ElevatorSchedule/Resources/ElevatorOuterOpen.jpg");
            }
            else
            {
                pictureElevator2Box.Load("/ElevatorSchedule/ElevatorSchedule/Resources/ElevatorOuterClose.jpg");
            }
            if (ElevatorController.elevators[2].ElevatorDoorStatus == DoorStatus.Open
                && ElevatorController.elevators[2].CurrentFloor == currentFloor.Id)
            {
                pictureElevator3Box.Load("/ElevatorSchedule/ElevatorSchedule/Resources/ElevatorOuterOpen.jpg");
            }
            else
            {
                pictureElevator3Box.Load("/ElevatorSchedule/ElevatorSchedule/Resources/ElevatorOuterClose.jpg");
            }
            if (ElevatorController.elevators[3].ElevatorDoorStatus == DoorStatus.Open
                && ElevatorController.elevators[3].CurrentFloor == currentFloor.Id)
            {
                pictureElevator4Box.Load("/ElevatorSchedule/ElevatorSchedule/Resources/ElevatorOuterOpen.jpg");
            }
            else
            {
                pictureElevator4Box.Load("/ElevatorSchedule/ElevatorSchedule/Resources/ElevatorOuterClose.jpg");
            }
            if (ElevatorController.elevators[4].ElevatorDoorStatus == DoorStatus.Open
                && ElevatorController.elevators[4].CurrentFloor == currentFloor.Id)
            {
                pictureElevator5Box.Load("/ElevatorSchedule/ElevatorSchedule/Resources/ElevatorOuterOpen.jpg");
            }
            else
            {
                pictureElevator5Box.Load("/ElevatorSchedule/ElevatorSchedule/Resources/ElevatorOuterClose.jpg");
            }
            #endregion

            if (currentFloor.FloorStatus == Status.Up)
            {
                await ButtonSet(Status.Up);
                await ButtonReset(Status.Down);
            }
            else if (currentFloor.FloorStatus == Status.Down)
            {
                await ButtonSet(Status.Down);
                await ButtonReset(Status.Up);
            }
            else if (currentFloor.FloorStatus == Status.UpAndDown)
            {
                await ButtonSet(Status.Up);
                await ButtonSet(Status.Down);
            }
            else
            {
                await ButtonReset(Status.Up);
                await ButtonReset(Status.Down);
            }
        }

        private async Task ButtonReset(Status status)
        {
            if (status == Status.Up)
            {
                buttonUp1.BackColor = Color.White;
                buttonUp1.Enabled = true;
                buttonUp2.BackColor = Color.White;
                buttonUp2.Enabled = true;
                buttonUp3.BackColor = Color.White;
                buttonUp3.Enabled = true;
                buttonUp4.BackColor = Color.White;
                buttonUp4.Enabled = true;
            }
            else 
            {
                buttonDown1.BackColor = Color.White;
                buttonDown1.Enabled = true;
                buttonDown2.BackColor = Color.White;
                buttonDown2.Enabled = true;
                buttonDown3.BackColor = Color.White;
                buttonDown3.Enabled = true;
                buttonDown4.BackColor = Color.White;
                buttonDown4.Enabled = true;
            }
        }

        private async Task ButtonSet(Status status)
        {
            if (status == Status.Up)
            {
                buttonUp1.BackColor = Color.Orange;
                buttonUp1.Enabled = false;
                buttonUp2.BackColor = Color.Orange;
                buttonUp2.Enabled = false;
                buttonUp3.BackColor = Color.Orange;
                buttonUp3.Enabled = false;
                buttonUp4.BackColor = Color.Orange;
                buttonUp4.Enabled = false;
            }
            else 
            {
                buttonDown1.BackColor = Color.Orange;
                buttonDown1.Enabled = false;
                buttonDown2.BackColor = Color.Orange;
                buttonDown2.Enabled = false;
                buttonDown3.BackColor = Color.Orange;
                buttonDown3.Enabled = false;
                buttonDown4.BackColor = Color.Orange;
                buttonDown4.Enabled = false;
            }
        }

        private async void SendRequest(int noOperationId, Status status)
        {
            if (currentFloor.Id == noOperationId)
            {
                return;
            }
            ///
            /// 如果当前楼层的状态为Idle，则直接设置为请求的状态；如果当前楼层的状态与请求的状态相反，则设置为UpAndDown
            ///
            if (currentFloor.FloorStatus == Status.Idle)
            {
                currentFloor.FloorStatus = status;
            }
            else if (currentFloor.FloorStatus == 3 - status)
            {
                currentFloor.FloorStatus = Status.UpAndDown;
            }
            SystemController.incomingQueue.Enqueue(new ExternalRequest(new Floor(currentFloor.Id) { FloorStatus = status }));
            await ButtonSet(status);
        }

        private async void buttonUp1_Click(object sender, EventArgs e)
        {
            SendRequest(20, Status.Up);
        }

        private async void buttonUp2_Click(object sender, EventArgs e)
        {
            SendRequest(20, Status.Up);
        }

        private async void buttonUp3_Click(object sender, EventArgs e)
        {
            SendRequest(20, Status.Up);
        }

        private async void buttonUp4_Click(object sender, EventArgs e)
        {
            SendRequest(20, Status.Up);
        }

        private async void buttonDown1_Click(object sender, EventArgs e)
        {
            SendRequest(1, Status.Down);
        }

        private async void buttonDown2_Click(object sender, EventArgs e)
        {
            SendRequest(1, Status.Down);
        }

        private async void buttonDown3_Click(object sender, EventArgs e)
        {
            SendRequest(1, Status.Down);
        }

        private async void buttonDown4_Click(object sender, EventArgs e)
        {
            SendRequest(1, Status.Down);
        }

        private async void Floor1MenuItem_Click(object sender, EventArgs e)
        {
            currentFloor = ElevatorController.floors[0];

            await LoadFromElevator();
        }

        private async void Floor2MenuItem_Click(object sender, EventArgs e)
        {
            currentFloor = ElevatorController.floors[1];

            await LoadFromElevator();
        }

        private async void Floor3MenuItem_Click(object sender, EventArgs e)
        {
            currentFloor = ElevatorController.floors[2];

            await LoadFromElevator();
        }

        private async void Floor4MenuItem_Click(object sender, EventArgs e)
        {
            currentFloor = ElevatorController.floors[3];
            
            await LoadFromElevator();
        }

        private async void Floor5MenuItem_Click(object sender, EventArgs e)
        {
            currentFloor = ElevatorController.floors[4];

            await LoadFromElevator();
        }

        private async void Floor6MenuItem_Click(object sender, EventArgs e)
        {
            currentFloor = ElevatorController.floors[5];

            await LoadFromElevator();
        }

        private async void Floor7MenuItem_Click(object sender, EventArgs e)
        {
            currentFloor = ElevatorController.floors[6];

            await LoadFromElevator();
        }

        private async void Floor8MenuItem_Click(object sender, EventArgs e)
        {
            currentFloor = ElevatorController.floors[7];

            await LoadFromElevator();
        }

        private async void Floor9MenuItem_Click(object sender, EventArgs e)
        {
            currentFloor = ElevatorController.floors[8];

            await LoadFromElevator();
        }

        private async void Floor10MenuItem_Click(object sender, EventArgs e)
        {
            currentFloor = ElevatorController.floors[9];

            await LoadFromElevator();
        }

        private async void Floor11MenuItem_Click(object sender, EventArgs e)
        {
            currentFloor = ElevatorController.floors[10];

            await LoadFromElevator();
        }

        private async void Floor12MenuItem_Click(object sender, EventArgs e)
        {
            currentFloor = ElevatorController.floors[11];

            await LoadFromElevator();
        }

        private async void Floor13MenuItem_Click(object sender, EventArgs e)
        {
            currentFloor = ElevatorController.floors[12];

            await LoadFromElevator();
        }

        private async void Floor14MenuItem_Click(object sender, EventArgs e)
        {
            currentFloor = ElevatorController.floors[13];

            await LoadFromElevator();
        }

        private async void Floor15MenuItem_Click(object sender, EventArgs e)
        {
            currentFloor = ElevatorController.floors[14];

            await LoadFromElevator();
        }

        private async void Floor16MenuItem_Click(object sender, EventArgs e)
        {
            currentFloor = ElevatorController.floors[15];

            await LoadFromElevator();
        }

        private async void Floor17MenuItem_Click(object sender, EventArgs e)
        {
            currentFloor = ElevatorController.floors[16];

            await LoadFromElevator();
        }

        private async void Floor18MenuItem_Click(object sender, EventArgs e)
        {
            currentFloor = ElevatorController.floors[17];

            await LoadFromElevator();
        }

        private async void Floor19MenuItem_Click(object sender, EventArgs e)
        {
            currentFloor = ElevatorController.floors[18];

            await LoadFromElevator();
        }

        private async void Floor20MenuItem_Click(object sender, EventArgs e)
        {
            currentFloor = ElevatorController.floors[19];

            await LoadFromElevator();
        }
    }
}
