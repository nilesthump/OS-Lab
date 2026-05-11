namespace ElevatorSchedule
{
    partial class MainForm
    {
        /// <summary>
        /// 必需的设计器变量。
        /// </summary>
        private System.ComponentModel.IContainer components = null;

        /// <summary>
        /// 清理所有正在使用的资源。
        /// </summary>
        /// <param name="disposing">如果应释放托管资源，为 true；否则为 false。</param>
        protected override void Dispose(bool disposing)
        {
            if (disposing && (components != null))
            {
                components.Dispose();
            }
            base.Dispose(disposing);
            Program.closeProcessSemaphore.Set();
        }

        #region Windows 窗体设计器生成的代码

        /// <summary>
        /// 设计器支持所需的方法 - 不要修改
        /// 使用代码编辑器修改此方法的内容。
        /// </summary>
        private void InitializeComponent()
        {
            this.mainMenuStrip = new System.Windows.Forms.MenuStrip();
            this.settingsMenuItem = new System.Windows.Forms.ToolStripMenuItem();
            this.monitorMenuItem = new System.Windows.Forms.ToolStripMenuItem();
            this.floorsMonitorMenuItem = new System.Windows.Forms.ToolStripMenuItem();
            this.elevatorsMonitorMenuItem = new System.Windows.Forms.ToolStripMenuItem();
            this.mainMenuStrip.SuspendLayout();
            this.SuspendLayout();
            // 
            // mainMenuStrip
            // 
            this.mainMenuStrip.GripMargin = new System.Windows.Forms.Padding(2, 2, 0, 2);
            this.mainMenuStrip.ImageScalingSize = new System.Drawing.Size(24, 24);
            this.mainMenuStrip.Items.AddRange(new System.Windows.Forms.ToolStripItem[] {
            this.settingsMenuItem,
            this.monitorMenuItem});
            this.mainMenuStrip.Location = new System.Drawing.Point(0, 0);
            this.mainMenuStrip.Name = "mainMenuStrip";
            this.mainMenuStrip.Size = new System.Drawing.Size(995, 32);
            this.mainMenuStrip.TabIndex = 0;
            this.mainMenuStrip.Text = "menuStrip1";
            // 
            // settingsMenuItem
            // 
            this.settingsMenuItem.Name = "settingsMenuItem";
            this.settingsMenuItem.Size = new System.Drawing.Size(62, 28);
            this.settingsMenuItem.Text = "设置";
            this.settingsMenuItem.Click += new System.EventHandler(this.settingsMenuItem_Click);
            // 
            // monitorMenuItem
            // 
            this.monitorMenuItem.DropDownItems.AddRange(new System.Windows.Forms.ToolStripItem[] {
            this.floorsMonitorMenuItem,
            this.elevatorsMonitorMenuItem});
            this.monitorMenuItem.Name = "monitorMenuItem";
            this.monitorMenuItem.Size = new System.Drawing.Size(62, 28);
            this.monitorMenuItem.Text = "监控";
            // 
            // floorsMonitorMenuItem
            // 
            this.floorsMonitorMenuItem.Name = "floorsMonitorMenuItem";
            this.floorsMonitorMenuItem.Size = new System.Drawing.Size(182, 34);
            this.floorsMonitorMenuItem.Text = "楼道监控";
            this.floorsMonitorMenuItem.Click += new System.EventHandler(this.floorsMonitorMenuItem_Click);
            // 
            // elevatorsMonitorMenuItem
            // 
            this.elevatorsMonitorMenuItem.Name = "elevatorsMonitorMenuItem";
            this.elevatorsMonitorMenuItem.Size = new System.Drawing.Size(182, 34);
            this.elevatorsMonitorMenuItem.Text = "电梯监控";
            this.elevatorsMonitorMenuItem.Click += new System.EventHandler(this.elevatorsMonitorMenuItem_Click);
            // 
            // MainForm
            // 
            this.AutoScaleDimensions = new System.Drawing.SizeF(9F, 18F);
            this.AutoScaleMode = System.Windows.Forms.AutoScaleMode.Font;
            this.ClientSize = new System.Drawing.Size(995, 637);
            this.Controls.Add(this.mainMenuStrip);
            this.MainMenuStrip = this.mainMenuStrip;
            this.Name = "MainForm";
            this.Text = "电梯调度系统";
            this.WindowState = System.Windows.Forms.FormWindowState.Maximized;
            this.mainMenuStrip.ResumeLayout(false);
            this.mainMenuStrip.PerformLayout();
            this.ResumeLayout(false);
            this.PerformLayout();

        }

        #endregion

        private System.Windows.Forms.MenuStrip mainMenuStrip;
        private System.Windows.Forms.ToolStripMenuItem monitorMenuItem;
        private System.Windows.Forms.ToolStripMenuItem floorsMonitorMenuItem;
        private System.Windows.Forms.ToolStripMenuItem elevatorsMonitorMenuItem;
        private System.Windows.Forms.ToolStripMenuItem settingsMenuItem;
    }
}

