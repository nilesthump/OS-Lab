using ElevatorSchedule.Controllers;
using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Data;
using System.Drawing;
using System.Linq;
using System.Text;
using System.Threading.Tasks;
using System.Windows.Forms;

namespace ElevatorSchedule.Forms
{
    public partial class SettingsForm : Form
    {
        public SettingsForm()
        {
            InitializeComponent();

            trackBarDelayTime.Value = ElevatorController.delayTime / 1000;
            labelDelayTime.Text = "当前延时：" + trackBarDelayTime.Value + "秒";

            labelDelayTime.Parent = trackBarDelayTime;
            labelDelayTime.Location = new Point(
                (trackBarDelayTime.Width - labelDelayTime.Width) / 2,
                (trackBarDelayTime.Height - labelDelayTime.Height) / 2);
            labelDelayTime.Anchor = AnchorStyles.None;

            trackBarDelayTime.Resize += (s, e) =>
            {
                labelDelayTime.Location = new Point(
                    (trackBarDelayTime.Width - labelDelayTime.Width) / 2,
                    (trackBarDelayTime.Height - labelDelayTime.Height) / 2);
            };
        }

        private void trackBarDelayTime_Scroll(object sender, EventArgs e)
        {
            ElevatorController.delayTime = trackBarDelayTime.Value * 1000;
            labelDelayTime.Text = "当前延时：" + trackBarDelayTime.Value + "秒";
        }
    }
}
