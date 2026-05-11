namespace ElevatorSchedule.Forms
{
    partial class SettingsForm
    {
        /// <summary>
        /// Required designer variable.
        /// </summary>
        private System.ComponentModel.IContainer components = null;

        /// <summary>
        /// Clean up any resources being used.
        /// </summary>
        /// <param name="disposing">true if managed resources should be disposed; otherwise, false.</param>
        protected override void Dispose(bool disposing)
        {
            if (disposing && (components != null))
            {
                components.Dispose();
            }
            base.Dispose(disposing);
        }

        #region Windows Form Designer generated code

        /// <summary>
        /// Required method for Designer support - do not modify
        /// the contents of this method with the code editor.
        /// </summary>
        private void InitializeComponent()
        {
            this.tableLayoutPanel1 = new System.Windows.Forms.TableLayoutPanel();
            this.trackBarDelayTime = new System.Windows.Forms.TrackBar();
            this.labelDelayTime = new System.Windows.Forms.Label();
            this.labelRunSpeed = new System.Windows.Forms.Label();
            this.tableLayoutPanel1.SuspendLayout();
            ((System.ComponentModel.ISupportInitialize)(this.trackBarDelayTime)).BeginInit();
            this.SuspendLayout();
            // 
            // tableLayoutPanel1
            // 
            this.tableLayoutPanel1.ColumnCount = 2;
            this.tableLayoutPanel1.ColumnStyles.Add(new System.Windows.Forms.ColumnStyle(System.Windows.Forms.SizeType.Percent, 15F));
            this.tableLayoutPanel1.ColumnStyles.Add(new System.Windows.Forms.ColumnStyle(System.Windows.Forms.SizeType.Percent, 85F));
            this.tableLayoutPanel1.Controls.Add(this.labelDelayTime, 1, 1);
            this.tableLayoutPanel1.Controls.Add(this.labelRunSpeed, 0, 0);
            this.tableLayoutPanel1.Controls.Add(this.trackBarDelayTime, 1, 0);
            this.tableLayoutPanel1.Dock = System.Windows.Forms.DockStyle.Fill;
            this.tableLayoutPanel1.Location = new System.Drawing.Point(0, 0);
            this.tableLayoutPanel1.Name = "tableLayoutPanel1";
            this.tableLayoutPanel1.RowCount = 2;
            this.tableLayoutPanel1.RowStyles.Add(new System.Windows.Forms.RowStyle(System.Windows.Forms.SizeType.Percent, 50F));
            this.tableLayoutPanel1.RowStyles.Add(new System.Windows.Forms.RowStyle(System.Windows.Forms.SizeType.Percent, 50F));
            this.tableLayoutPanel1.Size = new System.Drawing.Size(800, 450);
            this.tableLayoutPanel1.TabIndex = 0;
            // 
            // trackBarDelayTime
            // 
            this.trackBarDelayTime.Anchor = System.Windows.Forms.AnchorStyles.Top;
            this.trackBarDelayTime.AutoSize = false;
            this.trackBarDelayTime.Location = new System.Drawing.Point(123, 3);
            this.trackBarDelayTime.Minimum = 1;
            this.trackBarDelayTime.Name = "trackBarDelayTime";
            this.trackBarDelayTime.Size = new System.Drawing.Size(674, 100);
            this.trackBarDelayTime.TabIndex = 1;
            this.trackBarDelayTime.Value = 1;
            this.trackBarDelayTime.Scroll += new System.EventHandler(this.trackBarDelayTime_Scroll);
            // 
            // labelDelayTime
            // 
            this.labelDelayTime.Font = new System.Drawing.Font("楷体", 12F, System.Drawing.FontStyle.Regular, System.Drawing.GraphicsUnit.Point, ((byte)(134)));
            this.labelDelayTime.Location = new System.Drawing.Point(123, 225);
            this.labelDelayTime.Name = "labelDelayTime";
            this.labelDelayTime.Size = new System.Drawing.Size(180, 24);
            this.labelDelayTime.TabIndex = 2;
            this.labelDelayTime.Text = "label1";
            this.labelDelayTime.TextAlign = System.Drawing.ContentAlignment.TopCenter;
            // 
            // labelRunSpeed
            // 
            this.labelRunSpeed.Font = new System.Drawing.Font("楷体", 9F, System.Drawing.FontStyle.Bold, System.Drawing.GraphicsUnit.Point, ((byte)(134)));
            this.labelRunSpeed.Location = new System.Drawing.Point(3, 0);
            this.labelRunSpeed.Name = "labelRunSpeed";
            this.labelRunSpeed.Size = new System.Drawing.Size(114, 100);
            this.labelRunSpeed.TabIndex = 3;
            this.labelRunSpeed.Text = "运行速度";
            this.labelRunSpeed.TextAlign = System.Drawing.ContentAlignment.MiddleCenter;
            // 
            // SettingsForm
            // 
            this.AutoScaleDimensions = new System.Drawing.SizeF(9F, 18F);
            this.AutoScaleMode = System.Windows.Forms.AutoScaleMode.Font;
            this.ClientSize = new System.Drawing.Size(800, 450);
            this.Controls.Add(this.tableLayoutPanel1);
            this.Name = "SettingsForm";
            this.Text = "SettingsForm";
            this.tableLayoutPanel1.ResumeLayout(false);
            ((System.ComponentModel.ISupportInitialize)(this.trackBarDelayTime)).EndInit();
            this.ResumeLayout(false);

        }

        #endregion

        private System.Windows.Forms.TableLayoutPanel tableLayoutPanel1;
        private System.Windows.Forms.TrackBar trackBarDelayTime;
        private System.Windows.Forms.Label labelDelayTime;
        private System.Windows.Forms.Label labelRunSpeed;
    }
}