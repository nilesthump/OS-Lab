namespace ElevatorSchedule.Forms
{
    partial class ElevatorInnerForm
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
                updateTaskTokenSource?.Cancel();
                updateTaskTokenSource?.Dispose();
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
            this.labelFloor = new System.Windows.Forms.Label();
            this.pictureElevatorStatusBox = new System.Windows.Forms.PictureBox();
            this.flowLayoutPanel1 = new System.Windows.Forms.FlowLayoutPanel();
            this.buttonElevatorNo1 = new System.Windows.Forms.Button();
            this.buttonElevatorNo2 = new System.Windows.Forms.Button();
            this.buttonElevatorNo3 = new System.Windows.Forms.Button();
            this.buttonElevatorNo4 = new System.Windows.Forms.Button();
            this.buttonElevatorNo5 = new System.Windows.Forms.Button();
            this.flowLayoutPanel2 = new System.Windows.Forms.FlowLayoutPanel();
            this.buttonFloor20 = new System.Windows.Forms.Button();
            this.buttonFloor19 = new System.Windows.Forms.Button();
            this.buttonFloor18 = new System.Windows.Forms.Button();
            this.buttonFloor17 = new System.Windows.Forms.Button();
            this.buttonFloor16 = new System.Windows.Forms.Button();
            this.buttonFloor15 = new System.Windows.Forms.Button();
            this.buttonFloor14 = new System.Windows.Forms.Button();
            this.buttonFloor13 = new System.Windows.Forms.Button();
            this.buttonFloor12 = new System.Windows.Forms.Button();
            this.buttonFloor11 = new System.Windows.Forms.Button();
            this.buttonFloor10 = new System.Windows.Forms.Button();
            this.buttonFloor9 = new System.Windows.Forms.Button();
            this.buttonFloor8 = new System.Windows.Forms.Button();
            this.buttonFloor7 = new System.Windows.Forms.Button();
            this.buttonFloor6 = new System.Windows.Forms.Button();
            this.buttonFloor5 = new System.Windows.Forms.Button();
            this.buttonFloor4 = new System.Windows.Forms.Button();
            this.buttonFloor3 = new System.Windows.Forms.Button();
            this.buttonFloor2 = new System.Windows.Forms.Button();
            this.buttonFloor1 = new System.Windows.Forms.Button();
            this.flowLayoutPanel3 = new System.Windows.Forms.FlowLayoutPanel();
            this.buttonOpen = new System.Windows.Forms.Button();
            this.buttonClose = new System.Windows.Forms.Button();
            this.buttonFatal = new System.Windows.Forms.Button();
            this.buttonRestart = new System.Windows.Forms.Button();
            this.tableLayoutPanel1.SuspendLayout();
            ((System.ComponentModel.ISupportInitialize)(this.pictureElevatorStatusBox)).BeginInit();
            this.flowLayoutPanel1.SuspendLayout();
            this.flowLayoutPanel2.SuspendLayout();
            this.flowLayoutPanel3.SuspendLayout();
            this.SuspendLayout();
            // 
            // tableLayoutPanel1
            // 
            this.tableLayoutPanel1.ColumnCount = 3;
            this.tableLayoutPanel1.ColumnStyles.Add(new System.Windows.Forms.ColumnStyle(System.Windows.Forms.SizeType.Percent, 13F));
            this.tableLayoutPanel1.ColumnStyles.Add(new System.Windows.Forms.ColumnStyle(System.Windows.Forms.SizeType.Percent, 74F));
            this.tableLayoutPanel1.ColumnStyles.Add(new System.Windows.Forms.ColumnStyle(System.Windows.Forms.SizeType.Percent, 13F));
            this.tableLayoutPanel1.Controls.Add(this.labelFloor, 1, 0);
            this.tableLayoutPanel1.Controls.Add(this.pictureElevatorStatusBox, 1, 1);
            this.tableLayoutPanel1.Controls.Add(this.flowLayoutPanel1, 0, 2);
            this.tableLayoutPanel1.Controls.Add(this.flowLayoutPanel2, 2, 1);
            this.tableLayoutPanel1.Controls.Add(this.flowLayoutPanel3, 0, 1);
            this.tableLayoutPanel1.Dock = System.Windows.Forms.DockStyle.Fill;
            this.tableLayoutPanel1.Location = new System.Drawing.Point(0, 0);
            this.tableLayoutPanel1.Name = "tableLayoutPanel1";
            this.tableLayoutPanel1.RowCount = 3;
            this.tableLayoutPanel1.RowStyles.Add(new System.Windows.Forms.RowStyle(System.Windows.Forms.SizeType.Percent, 10F));
            this.tableLayoutPanel1.RowStyles.Add(new System.Windows.Forms.RowStyle(System.Windows.Forms.SizeType.Percent, 82F));
            this.tableLayoutPanel1.RowStyles.Add(new System.Windows.Forms.RowStyle(System.Windows.Forms.SizeType.Percent, 8F));
            this.tableLayoutPanel1.RowStyles.Add(new System.Windows.Forms.RowStyle(System.Windows.Forms.SizeType.Absolute, 20F));
            this.tableLayoutPanel1.Size = new System.Drawing.Size(800, 450);
            this.tableLayoutPanel1.TabIndex = 0;
            // 
            // labelFloor
            // 
            this.labelFloor.AutoSize = true;
            this.labelFloor.BackColor = System.Drawing.SystemColors.ActiveCaptionText;
            this.labelFloor.Dock = System.Windows.Forms.DockStyle.Fill;
            this.labelFloor.Font = new System.Drawing.Font("Snap ITC", 18F, System.Drawing.FontStyle.Bold, System.Drawing.GraphicsUnit.Point, ((byte)(0)));
            this.labelFloor.ForeColor = System.Drawing.Color.FromArgb(((int)(((byte)(192)))), ((int)(((byte)(0)))), ((int)(((byte)(0)))));
            this.labelFloor.Location = new System.Drawing.Point(107, 0);
            this.labelFloor.Name = "labelFloor";
            this.labelFloor.Size = new System.Drawing.Size(586, 45);
            this.labelFloor.TabIndex = 1;
            this.labelFloor.Text = "1";
            this.labelFloor.TextAlign = System.Drawing.ContentAlignment.MiddleCenter;
            // 
            // pictureElevatorStatusBox
            // 
            this.pictureElevatorStatusBox.BorderStyle = System.Windows.Forms.BorderStyle.Fixed3D;
            this.pictureElevatorStatusBox.Dock = System.Windows.Forms.DockStyle.Fill;
            this.pictureElevatorStatusBox.Location = new System.Drawing.Point(107, 48);
            this.pictureElevatorStatusBox.Name = "pictureElevatorStatusBox";
            this.pictureElevatorStatusBox.Size = new System.Drawing.Size(586, 363);
            this.pictureElevatorStatusBox.SizeMode = System.Windows.Forms.PictureBoxSizeMode.StretchImage;
            this.pictureElevatorStatusBox.TabIndex = 1;
            this.pictureElevatorStatusBox.TabStop = false;
            // 
            // flowLayoutPanel1
            // 
            this.tableLayoutPanel1.SetColumnSpan(this.flowLayoutPanel1, 3);
            this.flowLayoutPanel1.Controls.Add(this.buttonElevatorNo1);
            this.flowLayoutPanel1.Controls.Add(this.buttonElevatorNo2);
            this.flowLayoutPanel1.Controls.Add(this.buttonElevatorNo3);
            this.flowLayoutPanel1.Controls.Add(this.buttonElevatorNo4);
            this.flowLayoutPanel1.Controls.Add(this.buttonElevatorNo5);
            this.flowLayoutPanel1.Dock = System.Windows.Forms.DockStyle.Fill;
            this.flowLayoutPanel1.Location = new System.Drawing.Point(3, 417);
            this.flowLayoutPanel1.Name = "flowLayoutPanel1";
            this.flowLayoutPanel1.Size = new System.Drawing.Size(794, 30);
            this.flowLayoutPanel1.TabIndex = 0;
            // 
            // buttonElevatorNo1
            // 
            this.buttonElevatorNo1.AutoSize = true;
            this.buttonElevatorNo1.Dock = System.Windows.Forms.DockStyle.Fill;
            this.buttonElevatorNo1.Location = new System.Drawing.Point(3, 3);
            this.buttonElevatorNo1.Name = "buttonElevatorNo1";
            this.buttonElevatorNo1.Size = new System.Drawing.Size(81, 28);
            this.buttonElevatorNo1.TabIndex = 0;
            this.buttonElevatorNo1.Text = "1号电梯";
            this.buttonElevatorNo1.UseVisualStyleBackColor = true;
            this.buttonElevatorNo1.Click += new System.EventHandler(this.buttonElevatorNo1_Click);
            // 
            // buttonElevatorNo2
            // 
            this.buttonElevatorNo2.AutoSize = true;
            this.buttonElevatorNo2.Dock = System.Windows.Forms.DockStyle.Fill;
            this.buttonElevatorNo2.Location = new System.Drawing.Point(90, 3);
            this.buttonElevatorNo2.Name = "buttonElevatorNo2";
            this.buttonElevatorNo2.Size = new System.Drawing.Size(81, 28);
            this.buttonElevatorNo2.TabIndex = 1;
            this.buttonElevatorNo2.Text = "2号电梯";
            this.buttonElevatorNo2.UseVisualStyleBackColor = true;
            this.buttonElevatorNo2.Click += new System.EventHandler(this.buttonElevatorNo2_Click);
            // 
            // buttonElevatorNo3
            // 
            this.buttonElevatorNo3.AutoSize = true;
            this.buttonElevatorNo3.Dock = System.Windows.Forms.DockStyle.Fill;
            this.buttonElevatorNo3.Location = new System.Drawing.Point(177, 3);
            this.buttonElevatorNo3.Name = "buttonElevatorNo3";
            this.buttonElevatorNo3.Size = new System.Drawing.Size(81, 28);
            this.buttonElevatorNo3.TabIndex = 2;
            this.buttonElevatorNo3.Text = "3号电梯";
            this.buttonElevatorNo3.UseVisualStyleBackColor = true;
            this.buttonElevatorNo3.Click += new System.EventHandler(this.buttonElevatorNo3_Click);
            // 
            // buttonElevatorNo4
            // 
            this.buttonElevatorNo4.AutoSize = true;
            this.buttonElevatorNo4.Dock = System.Windows.Forms.DockStyle.Fill;
            this.buttonElevatorNo4.Location = new System.Drawing.Point(264, 3);
            this.buttonElevatorNo4.Name = "buttonElevatorNo4";
            this.buttonElevatorNo4.Size = new System.Drawing.Size(81, 28);
            this.buttonElevatorNo4.TabIndex = 3;
            this.buttonElevatorNo4.Text = "4号电梯";
            this.buttonElevatorNo4.UseVisualStyleBackColor = true;
            this.buttonElevatorNo4.Click += new System.EventHandler(this.buttonElevatorNo4_Click);
            // 
            // buttonElevatorNo5
            // 
            this.buttonElevatorNo5.AutoSize = true;
            this.buttonElevatorNo5.Dock = System.Windows.Forms.DockStyle.Fill;
            this.buttonElevatorNo5.Location = new System.Drawing.Point(351, 3);
            this.buttonElevatorNo5.Name = "buttonElevatorNo5";
            this.buttonElevatorNo5.Size = new System.Drawing.Size(81, 28);
            this.buttonElevatorNo5.TabIndex = 4;
            this.buttonElevatorNo5.Text = "5号电梯";
            this.buttonElevatorNo5.UseVisualStyleBackColor = true;
            this.buttonElevatorNo5.Click += new System.EventHandler(this.buttonElevatorNo5_Click);
            // 
            // flowLayoutPanel2
            // 
            this.flowLayoutPanel2.Controls.Add(this.buttonFloor20);
            this.flowLayoutPanel2.Controls.Add(this.buttonFloor19);
            this.flowLayoutPanel2.Controls.Add(this.buttonFloor18);
            this.flowLayoutPanel2.Controls.Add(this.buttonFloor17);
            this.flowLayoutPanel2.Controls.Add(this.buttonFloor16);
            this.flowLayoutPanel2.Controls.Add(this.buttonFloor15);
            this.flowLayoutPanel2.Controls.Add(this.buttonFloor14);
            this.flowLayoutPanel2.Controls.Add(this.buttonFloor13);
            this.flowLayoutPanel2.Controls.Add(this.buttonFloor12);
            this.flowLayoutPanel2.Controls.Add(this.buttonFloor11);
            this.flowLayoutPanel2.Controls.Add(this.buttonFloor10);
            this.flowLayoutPanel2.Controls.Add(this.buttonFloor9);
            this.flowLayoutPanel2.Controls.Add(this.buttonFloor8);
            this.flowLayoutPanel2.Controls.Add(this.buttonFloor7);
            this.flowLayoutPanel2.Controls.Add(this.buttonFloor6);
            this.flowLayoutPanel2.Controls.Add(this.buttonFloor5);
            this.flowLayoutPanel2.Controls.Add(this.buttonFloor4);
            this.flowLayoutPanel2.Controls.Add(this.buttonFloor3);
            this.flowLayoutPanel2.Controls.Add(this.buttonFloor2);
            this.flowLayoutPanel2.Controls.Add(this.buttonFloor1);
            this.flowLayoutPanel2.Dock = System.Windows.Forms.DockStyle.Fill;
            this.flowLayoutPanel2.FlowDirection = System.Windows.Forms.FlowDirection.TopDown;
            this.flowLayoutPanel2.Location = new System.Drawing.Point(699, 48);
            this.flowLayoutPanel2.Name = "flowLayoutPanel2";
            this.flowLayoutPanel2.Size = new System.Drawing.Size(98, 363);
            this.flowLayoutPanel2.TabIndex = 2;
            // 
            // buttonFloor20
            // 
            this.buttonFloor20.AutoSize = true;
            this.buttonFloor20.Location = new System.Drawing.Point(3, 3);
            this.buttonFloor20.Name = "buttonFloor20";
            this.buttonFloor20.Size = new System.Drawing.Size(75, 50);
            this.buttonFloor20.TabIndex = 1;
            this.buttonFloor20.Text = "20";
            this.buttonFloor20.UseVisualStyleBackColor = true;
            this.buttonFloor20.Click += new System.EventHandler(this.buttonFloor20_Click);
            // 
            // buttonFloor19
            // 
            this.buttonFloor19.AutoSize = true;
            this.buttonFloor19.Location = new System.Drawing.Point(3, 59);
            this.buttonFloor19.Name = "buttonFloor19";
            this.buttonFloor19.Size = new System.Drawing.Size(75, 50);
            this.buttonFloor19.TabIndex = 0;
            this.buttonFloor19.Text = "19";
            this.buttonFloor19.UseVisualStyleBackColor = true;
            this.buttonFloor19.Click += new System.EventHandler(this.buttonFloor19_Click);
            // 
            // buttonFloor18
            // 
            this.buttonFloor18.AutoSize = true;
            this.buttonFloor18.Location = new System.Drawing.Point(3, 115);
            this.buttonFloor18.Name = "buttonFloor18";
            this.buttonFloor18.Size = new System.Drawing.Size(75, 50);
            this.buttonFloor18.TabIndex = 3;
            this.buttonFloor18.Text = "18";
            this.buttonFloor18.UseVisualStyleBackColor = true;
            this.buttonFloor18.Click += new System.EventHandler(this.buttonFloor18_Click);
            // 
            // buttonFloor17
            // 
            this.buttonFloor17.AutoSize = true;
            this.buttonFloor17.Location = new System.Drawing.Point(3, 171);
            this.buttonFloor17.Name = "buttonFloor17";
            this.buttonFloor17.Size = new System.Drawing.Size(75, 50);
            this.buttonFloor17.TabIndex = 2;
            this.buttonFloor17.Text = "17";
            this.buttonFloor17.UseVisualStyleBackColor = true;
            this.buttonFloor17.Click += new System.EventHandler(this.buttonFloor17_Click);
            // 
            // buttonFloor16
            // 
            this.buttonFloor16.AutoSize = true;
            this.buttonFloor16.Location = new System.Drawing.Point(3, 227);
            this.buttonFloor16.Name = "buttonFloor16";
            this.buttonFloor16.Size = new System.Drawing.Size(75, 50);
            this.buttonFloor16.TabIndex = 5;
            this.buttonFloor16.Text = "16";
            this.buttonFloor16.UseVisualStyleBackColor = true;
            this.buttonFloor16.Click += new System.EventHandler(this.buttonFloor16_Click);
            // 
            // buttonFloor15
            // 
            this.buttonFloor15.AutoSize = true;
            this.buttonFloor15.Location = new System.Drawing.Point(3, 283);
            this.buttonFloor15.Name = "buttonFloor15";
            this.buttonFloor15.Size = new System.Drawing.Size(75, 50);
            this.buttonFloor15.TabIndex = 4;
            this.buttonFloor15.Text = "15";
            this.buttonFloor15.UseVisualStyleBackColor = true;
            this.buttonFloor15.Click += new System.EventHandler(this.buttonFloor15_Click);
            // 
            // buttonFloor14
            // 
            this.buttonFloor14.AutoSize = true;
            this.buttonFloor14.Location = new System.Drawing.Point(84, 3);
            this.buttonFloor14.Name = "buttonFloor14";
            this.buttonFloor14.Size = new System.Drawing.Size(75, 50);
            this.buttonFloor14.TabIndex = 7;
            this.buttonFloor14.Text = "14";
            this.buttonFloor14.UseVisualStyleBackColor = true;
            this.buttonFloor14.Click += new System.EventHandler(this.buttonFloor14_Click);
            // 
            // buttonFloor13
            // 
            this.buttonFloor13.AutoSize = true;
            this.buttonFloor13.Location = new System.Drawing.Point(84, 59);
            this.buttonFloor13.Name = "buttonFloor13";
            this.buttonFloor13.Size = new System.Drawing.Size(75, 50);
            this.buttonFloor13.TabIndex = 6;
            this.buttonFloor13.Text = "13";
            this.buttonFloor13.UseVisualStyleBackColor = true;
            this.buttonFloor13.Click += new System.EventHandler(this.buttonFloor13_Click);
            // 
            // buttonFloor12
            // 
            this.buttonFloor12.AutoSize = true;
            this.buttonFloor12.Location = new System.Drawing.Point(84, 115);
            this.buttonFloor12.Name = "buttonFloor12";
            this.buttonFloor12.Size = new System.Drawing.Size(75, 50);
            this.buttonFloor12.TabIndex = 9;
            this.buttonFloor12.Text = "12";
            this.buttonFloor12.UseVisualStyleBackColor = true;
            this.buttonFloor12.Click += new System.EventHandler(this.buttonFloor12_Click);
            // 
            // buttonFloor11
            // 
            this.buttonFloor11.AutoSize = true;
            this.buttonFloor11.Location = new System.Drawing.Point(84, 171);
            this.buttonFloor11.Name = "buttonFloor11";
            this.buttonFloor11.Size = new System.Drawing.Size(75, 50);
            this.buttonFloor11.TabIndex = 8;
            this.buttonFloor11.Text = "11";
            this.buttonFloor11.UseVisualStyleBackColor = true;
            this.buttonFloor11.Click += new System.EventHandler(this.buttonFloor11_Click);
            // 
            // buttonFloor10
            // 
            this.buttonFloor10.AutoSize = true;
            this.buttonFloor10.Location = new System.Drawing.Point(84, 227);
            this.buttonFloor10.Name = "buttonFloor10";
            this.buttonFloor10.Size = new System.Drawing.Size(75, 50);
            this.buttonFloor10.TabIndex = 11;
            this.buttonFloor10.Text = "10";
            this.buttonFloor10.UseVisualStyleBackColor = true;
            this.buttonFloor10.Click += new System.EventHandler(this.buttonFloor10_Click);
            // 
            // buttonFloor9
            // 
            this.buttonFloor9.AutoSize = true;
            this.buttonFloor9.Location = new System.Drawing.Point(84, 283);
            this.buttonFloor9.Name = "buttonFloor9";
            this.buttonFloor9.Size = new System.Drawing.Size(75, 50);
            this.buttonFloor9.TabIndex = 10;
            this.buttonFloor9.Text = "9";
            this.buttonFloor9.UseVisualStyleBackColor = true;
            this.buttonFloor9.Click += new System.EventHandler(this.buttonFloor9_Click);
            // 
            // buttonFloor8
            // 
            this.buttonFloor8.AutoSize = true;
            this.buttonFloor8.Location = new System.Drawing.Point(165, 3);
            this.buttonFloor8.Name = "buttonFloor8";
            this.buttonFloor8.Size = new System.Drawing.Size(75, 50);
            this.buttonFloor8.TabIndex = 13;
            this.buttonFloor8.Text = "8";
            this.buttonFloor8.UseVisualStyleBackColor = true;
            this.buttonFloor8.Click += new System.EventHandler(this.buttonFloor8_Click);
            // 
            // buttonFloor7
            // 
            this.buttonFloor7.AutoSize = true;
            this.buttonFloor7.Location = new System.Drawing.Point(165, 59);
            this.buttonFloor7.Name = "buttonFloor7";
            this.buttonFloor7.Size = new System.Drawing.Size(75, 50);
            this.buttonFloor7.TabIndex = 12;
            this.buttonFloor7.Text = "7";
            this.buttonFloor7.UseVisualStyleBackColor = true;
            this.buttonFloor7.Click += new System.EventHandler(this.buttonFloor7_Click);
            // 
            // buttonFloor6
            // 
            this.buttonFloor6.AutoSize = true;
            this.buttonFloor6.Location = new System.Drawing.Point(165, 115);
            this.buttonFloor6.Name = "buttonFloor6";
            this.buttonFloor6.Size = new System.Drawing.Size(75, 50);
            this.buttonFloor6.TabIndex = 15;
            this.buttonFloor6.Text = "6";
            this.buttonFloor6.UseVisualStyleBackColor = true;
            this.buttonFloor6.Click += new System.EventHandler(this.buttonFloor6_Click);
            // 
            // buttonFloor5
            // 
            this.buttonFloor5.AutoSize = true;
            this.buttonFloor5.Location = new System.Drawing.Point(165, 171);
            this.buttonFloor5.Name = "buttonFloor5";
            this.buttonFloor5.Size = new System.Drawing.Size(75, 50);
            this.buttonFloor5.TabIndex = 14;
            this.buttonFloor5.Text = "5";
            this.buttonFloor5.UseVisualStyleBackColor = true;
            this.buttonFloor5.Click += new System.EventHandler(this.buttonFloor5_Click);
            // 
            // buttonFloor4
            // 
            this.buttonFloor4.AutoSize = true;
            this.buttonFloor4.Location = new System.Drawing.Point(165, 227);
            this.buttonFloor4.Name = "buttonFloor4";
            this.buttonFloor4.Size = new System.Drawing.Size(75, 50);
            this.buttonFloor4.TabIndex = 17;
            this.buttonFloor4.Text = "4";
            this.buttonFloor4.UseVisualStyleBackColor = true;
            this.buttonFloor4.Click += new System.EventHandler(this.buttonFloor4_Click);
            // 
            // buttonFloor3
            // 
            this.buttonFloor3.AutoSize = true;
            this.buttonFloor3.Location = new System.Drawing.Point(165, 283);
            this.buttonFloor3.Name = "buttonFloor3";
            this.buttonFloor3.Size = new System.Drawing.Size(75, 50);
            this.buttonFloor3.TabIndex = 16;
            this.buttonFloor3.Text = "3";
            this.buttonFloor3.UseVisualStyleBackColor = true;
            this.buttonFloor3.Click += new System.EventHandler(this.buttonFloor3_Click);
            // 
            // buttonFloor2
            // 
            this.buttonFloor2.AutoSize = true;
            this.buttonFloor2.Location = new System.Drawing.Point(246, 3);
            this.buttonFloor2.Name = "buttonFloor2";
            this.buttonFloor2.Size = new System.Drawing.Size(75, 50);
            this.buttonFloor2.TabIndex = 19;
            this.buttonFloor2.Text = "2";
            this.buttonFloor2.UseVisualStyleBackColor = true;
            this.buttonFloor2.Click += new System.EventHandler(this.buttonFloor2_Click);
            // 
            // buttonFloor1
            // 
            this.buttonFloor1.AutoSize = true;
            this.buttonFloor1.Location = new System.Drawing.Point(246, 59);
            this.buttonFloor1.Name = "buttonFloor1";
            this.buttonFloor1.Size = new System.Drawing.Size(75, 50);
            this.buttonFloor1.TabIndex = 18;
            this.buttonFloor1.Text = "1";
            this.buttonFloor1.UseVisualStyleBackColor = true;
            this.buttonFloor1.Click += new System.EventHandler(this.buttonFloor1_Click);
            // 
            // flowLayoutPanel3
            // 
            this.flowLayoutPanel3.Anchor = System.Windows.Forms.AnchorStyles.Left;
            this.flowLayoutPanel3.AutoSize = true;
            this.flowLayoutPanel3.Controls.Add(this.buttonOpen);
            this.flowLayoutPanel3.Controls.Add(this.buttonClose);
            this.flowLayoutPanel3.Controls.Add(this.buttonFatal);
            this.flowLayoutPanel3.Controls.Add(this.buttonRestart);
            this.flowLayoutPanel3.Location = new System.Drawing.Point(3, 67);
            this.flowLayoutPanel3.Name = "flowLayoutPanel3";
            this.flowLayoutPanel3.Size = new System.Drawing.Size(81, 324);
            this.flowLayoutPanel3.TabIndex = 3;
            // 
            // buttonOpen
            // 
            this.buttonOpen.Font = new System.Drawing.Font("宋体", 16F, System.Drawing.FontStyle.Regular, System.Drawing.GraphicsUnit.Point, ((byte)(134)));
            this.buttonOpen.Location = new System.Drawing.Point(3, 3);
            this.buttonOpen.Name = "buttonOpen";
            this.buttonOpen.Size = new System.Drawing.Size(75, 75);
            this.buttonOpen.TabIndex = 0;
            this.buttonOpen.Text = "◀▶";
            this.buttonOpen.UseVisualStyleBackColor = true;
            this.buttonOpen.Click += new System.EventHandler(this.buttonOpen_Click);
            // 
            // buttonClose
            // 
            this.buttonClose.Font = new System.Drawing.Font("宋体", 16F, System.Drawing.FontStyle.Regular, System.Drawing.GraphicsUnit.Point, ((byte)(134)));
            this.buttonClose.Location = new System.Drawing.Point(3, 84);
            this.buttonClose.Name = "buttonClose";
            this.buttonClose.Size = new System.Drawing.Size(75, 75);
            this.buttonClose.TabIndex = 1;
            this.buttonClose.Text = "▶◀";
            this.buttonClose.UseVisualStyleBackColor = true;
            this.buttonClose.Click += new System.EventHandler(this.buttonClose_Click);
            // 
            // buttonFatal
            // 
            this.buttonFatal.Font = new System.Drawing.Font("宋体", 16F, System.Drawing.FontStyle.Regular, System.Drawing.GraphicsUnit.Point, ((byte)(134)));
            this.buttonFatal.ForeColor = System.Drawing.Color.FromArgb(((int)(((byte)(192)))), ((int)(((byte)(64)))), ((int)(((byte)(0)))));
            this.buttonFatal.Location = new System.Drawing.Point(3, 165);
            this.buttonFatal.Name = "buttonFatal";
            this.buttonFatal.Size = new System.Drawing.Size(75, 75);
            this.buttonFatal.TabIndex = 2;
            this.buttonFatal.Text = "⚠";
            this.buttonFatal.UseVisualStyleBackColor = true;
            this.buttonFatal.Click += new System.EventHandler(this.buttonFatal_Click);
            // 
            // buttonRestart
            // 
            this.buttonRestart.Font = new System.Drawing.Font("宋体", 22F, System.Drawing.FontStyle.Regular, System.Drawing.GraphicsUnit.Point, ((byte)(134)));
            this.buttonRestart.ForeColor = System.Drawing.SystemColors.HotTrack;
            this.buttonRestart.Location = new System.Drawing.Point(3, 246);
            this.buttonRestart.Name = "buttonRestart";
            this.buttonRestart.Size = new System.Drawing.Size(75, 75);
            this.buttonRestart.TabIndex = 3;
            this.buttonRestart.Text = "↺";
            this.buttonRestart.UseVisualStyleBackColor = true;
            this.buttonRestart.Click += new System.EventHandler(this.buttonRestart_Click);
            // 
            // ElevatorInnerForm
            // 
            this.AutoScaleDimensions = new System.Drawing.SizeF(9F, 18F);
            this.AutoScaleMode = System.Windows.Forms.AutoScaleMode.Font;
            this.ClientSize = new System.Drawing.Size(800, 450);
            this.Controls.Add(this.tableLayoutPanel1);
            this.Name = "ElevatorInnerForm";
            this.Text = "电梯监控";
            this.tableLayoutPanel1.ResumeLayout(false);
            this.tableLayoutPanel1.PerformLayout();
            ((System.ComponentModel.ISupportInitialize)(this.pictureElevatorStatusBox)).EndInit();
            this.flowLayoutPanel1.ResumeLayout(false);
            this.flowLayoutPanel1.PerformLayout();
            this.flowLayoutPanel2.ResumeLayout(false);
            this.flowLayoutPanel2.PerformLayout();
            this.flowLayoutPanel3.ResumeLayout(false);
            this.ResumeLayout(false);

        }

        #endregion

        private System.Windows.Forms.TableLayoutPanel tableLayoutPanel1;
        private System.Windows.Forms.FlowLayoutPanel flowLayoutPanel1;
        private System.Windows.Forms.Button buttonElevatorNo1;
        private System.Windows.Forms.Button buttonElevatorNo2;
        private System.Windows.Forms.Button buttonElevatorNo3;
        private System.Windows.Forms.Button buttonElevatorNo4;
        private System.Windows.Forms.Button buttonElevatorNo5;
        private System.Windows.Forms.PictureBox pictureElevatorStatusBox;
        private System.Windows.Forms.FlowLayoutPanel flowLayoutPanel2;
        private System.Windows.Forms.Button buttonFloor19;
        private System.Windows.Forms.Button buttonFloor20;
        private System.Windows.Forms.Button buttonFloor17;
        private System.Windows.Forms.Button buttonFloor18;
        private System.Windows.Forms.Button buttonFloor15;
        private System.Windows.Forms.Button buttonFloor16;
        private System.Windows.Forms.Button buttonFloor13;
        private System.Windows.Forms.Button buttonFloor14;
        private System.Windows.Forms.Button buttonFloor11;
        private System.Windows.Forms.Button buttonFloor12;
        private System.Windows.Forms.Button buttonFloor9;
        private System.Windows.Forms.Button buttonFloor10;
        private System.Windows.Forms.Button buttonFloor7;
        private System.Windows.Forms.Button buttonFloor8;
        private System.Windows.Forms.Button buttonFloor5;
        private System.Windows.Forms.Button buttonFloor6;
        private System.Windows.Forms.Button buttonFloor3;
        private System.Windows.Forms.Button buttonFloor4;
        private System.Windows.Forms.Button buttonFloor1;
        private System.Windows.Forms.Button buttonFloor2;
        private System.Windows.Forms.Label labelFloor;
        private System.Windows.Forms.FlowLayoutPanel flowLayoutPanel3;
        private System.Windows.Forms.Button buttonOpen;
        private System.Windows.Forms.Button buttonClose;
        private System.Windows.Forms.Button buttonFatal;
        private System.Windows.Forms.Button buttonRestart;
    }
}