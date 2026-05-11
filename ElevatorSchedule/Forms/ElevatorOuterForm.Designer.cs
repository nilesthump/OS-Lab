namespace ElevatorSchedule.Forms
{
    partial class ElevatorOuterForm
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
            this.flowLayoutPanel3 = new System.Windows.Forms.FlowLayoutPanel();
            this.buttonUp3 = new System.Windows.Forms.Button();
            this.buttonDown3 = new System.Windows.Forms.Button();
            this.flowLayoutPanel2 = new System.Windows.Forms.FlowLayoutPanel();
            this.buttonUp2 = new System.Windows.Forms.Button();
            this.buttonDown2 = new System.Windows.Forms.Button();
            this.flowLayoutPanel1 = new System.Windows.Forms.FlowLayoutPanel();
            this.buttonUp1 = new System.Windows.Forms.Button();
            this.buttonDown1 = new System.Windows.Forms.Button();
            this.pictureElevator1Box = new System.Windows.Forms.PictureBox();
            this.pictureElevator2Box = new System.Windows.Forms.PictureBox();
            this.pictureElevator3Box = new System.Windows.Forms.PictureBox();
            this.pictureElevator4Box = new System.Windows.Forms.PictureBox();
            this.pictureElevator5Box = new System.Windows.Forms.PictureBox();
            this.labelElevator1 = new System.Windows.Forms.Label();
            this.labelElevator2 = new System.Windows.Forms.Label();
            this.labelElevator3 = new System.Windows.Forms.Label();
            this.labelElevator4 = new System.Windows.Forms.Label();
            this.labelElevator5 = new System.Windows.Forms.Label();
            this.labelFloor = new System.Windows.Forms.Label();
            this.flowLayoutPanel4 = new System.Windows.Forms.FlowLayoutPanel();
            this.buttonUp4 = new System.Windows.Forms.Button();
            this.buttonDown4 = new System.Windows.Forms.Button();
            this.menuStrip1 = new System.Windows.Forms.MenuStrip();
            this.FloorTransformMenuItem = new System.Windows.Forms.ToolStripMenuItem();
            this.Floor16To20MenuItem = new System.Windows.Forms.ToolStripMenuItem();
            this.Floor16MenuItem = new System.Windows.Forms.ToolStripMenuItem();
            this.Floor17MenuItem = new System.Windows.Forms.ToolStripMenuItem();
            this.Floor18MenuItem = new System.Windows.Forms.ToolStripMenuItem();
            this.Floor19MenuItem = new System.Windows.Forms.ToolStripMenuItem();
            this.Floor20MenuItem = new System.Windows.Forms.ToolStripMenuItem();
            this.Floor11To15MenuItem = new System.Windows.Forms.ToolStripMenuItem();
            this.Floor11MenuItem = new System.Windows.Forms.ToolStripMenuItem();
            this.Floor12MenuItem = new System.Windows.Forms.ToolStripMenuItem();
            this.Floor13MenuItem = new System.Windows.Forms.ToolStripMenuItem();
            this.Floor14MenuItem = new System.Windows.Forms.ToolStripMenuItem();
            this.Floor15MenuItem = new System.Windows.Forms.ToolStripMenuItem();
            this.Floor6To10MenuItem = new System.Windows.Forms.ToolStripMenuItem();
            this.Floor6MenuItem = new System.Windows.Forms.ToolStripMenuItem();
            this.Floor7MenuItem = new System.Windows.Forms.ToolStripMenuItem();
            this.Floor8MenuItem = new System.Windows.Forms.ToolStripMenuItem();
            this.Floor9MenuItem = new System.Windows.Forms.ToolStripMenuItem();
            this.Floor10MenuItem = new System.Windows.Forms.ToolStripMenuItem();
            this.Floor1To5MenuItem = new System.Windows.Forms.ToolStripMenuItem();
            this.Floor1MenuItem = new System.Windows.Forms.ToolStripMenuItem();
            this.Floor2MenuItem = new System.Windows.Forms.ToolStripMenuItem();
            this.Floor3MenuItem = new System.Windows.Forms.ToolStripMenuItem();
            this.Floor4MenuItem = new System.Windows.Forms.ToolStripMenuItem();
            this.Floor5MenuItem = new System.Windows.Forms.ToolStripMenuItem();
            this.tableLayoutPanel1.SuspendLayout();
            this.flowLayoutPanel3.SuspendLayout();
            this.flowLayoutPanel2.SuspendLayout();
            this.flowLayoutPanel1.SuspendLayout();
            ((System.ComponentModel.ISupportInitialize)(this.pictureElevator1Box)).BeginInit();
            ((System.ComponentModel.ISupportInitialize)(this.pictureElevator2Box)).BeginInit();
            ((System.ComponentModel.ISupportInitialize)(this.pictureElevator3Box)).BeginInit();
            ((System.ComponentModel.ISupportInitialize)(this.pictureElevator4Box)).BeginInit();
            ((System.ComponentModel.ISupportInitialize)(this.pictureElevator5Box)).BeginInit();
            this.flowLayoutPanel4.SuspendLayout();
            this.menuStrip1.SuspendLayout();
            this.SuspendLayout();
            // 
            // tableLayoutPanel1
            // 
            this.tableLayoutPanel1.ColumnCount = 11;
            this.tableLayoutPanel1.ColumnStyles.Add(new System.Windows.Forms.ColumnStyle(System.Windows.Forms.SizeType.Percent, 2F));
            this.tableLayoutPanel1.ColumnStyles.Add(new System.Windows.Forms.ColumnStyle(System.Windows.Forms.SizeType.Percent, 16F));
            this.tableLayoutPanel1.ColumnStyles.Add(new System.Windows.Forms.ColumnStyle(System.Windows.Forms.SizeType.Percent, 4F));
            this.tableLayoutPanel1.ColumnStyles.Add(new System.Windows.Forms.ColumnStyle(System.Windows.Forms.SizeType.Percent, 16F));
            this.tableLayoutPanel1.ColumnStyles.Add(new System.Windows.Forms.ColumnStyle(System.Windows.Forms.SizeType.Percent, 4F));
            this.tableLayoutPanel1.ColumnStyles.Add(new System.Windows.Forms.ColumnStyle(System.Windows.Forms.SizeType.Percent, 16F));
            this.tableLayoutPanel1.ColumnStyles.Add(new System.Windows.Forms.ColumnStyle(System.Windows.Forms.SizeType.Percent, 4F));
            this.tableLayoutPanel1.ColumnStyles.Add(new System.Windows.Forms.ColumnStyle(System.Windows.Forms.SizeType.Percent, 16F));
            this.tableLayoutPanel1.ColumnStyles.Add(new System.Windows.Forms.ColumnStyle(System.Windows.Forms.SizeType.Percent, 4F));
            this.tableLayoutPanel1.ColumnStyles.Add(new System.Windows.Forms.ColumnStyle(System.Windows.Forms.SizeType.Percent, 16F));
            this.tableLayoutPanel1.ColumnStyles.Add(new System.Windows.Forms.ColumnStyle(System.Windows.Forms.SizeType.Percent, 2F));
            this.tableLayoutPanel1.Controls.Add(this.flowLayoutPanel3, 6, 2);
            this.tableLayoutPanel1.Controls.Add(this.flowLayoutPanel2, 4, 2);
            this.tableLayoutPanel1.Controls.Add(this.flowLayoutPanel1, 2, 2);
            this.tableLayoutPanel1.Controls.Add(this.pictureElevator1Box, 1, 2);
            this.tableLayoutPanel1.Controls.Add(this.pictureElevator2Box, 3, 2);
            this.tableLayoutPanel1.Controls.Add(this.pictureElevator3Box, 5, 2);
            this.tableLayoutPanel1.Controls.Add(this.pictureElevator4Box, 7, 2);
            this.tableLayoutPanel1.Controls.Add(this.pictureElevator5Box, 9, 2);
            this.tableLayoutPanel1.Controls.Add(this.labelElevator1, 1, 1);
            this.tableLayoutPanel1.Controls.Add(this.labelElevator2, 3, 1);
            this.tableLayoutPanel1.Controls.Add(this.labelElevator3, 5, 1);
            this.tableLayoutPanel1.Controls.Add(this.labelElevator4, 7, 1);
            this.tableLayoutPanel1.Controls.Add(this.labelElevator5, 9, 1);
            this.tableLayoutPanel1.Controls.Add(this.labelFloor, 3, 0);
            this.tableLayoutPanel1.Controls.Add(this.flowLayoutPanel4, 8, 2);
            this.tableLayoutPanel1.Dock = System.Windows.Forms.DockStyle.Fill;
            this.tableLayoutPanel1.Location = new System.Drawing.Point(0, 0);
            this.tableLayoutPanel1.Name = "tableLayoutPanel1";
            this.tableLayoutPanel1.RowCount = 3;
            this.tableLayoutPanel1.RowStyles.Add(new System.Windows.Forms.RowStyle(System.Windows.Forms.SizeType.Percent, 10F));
            this.tableLayoutPanel1.RowStyles.Add(new System.Windows.Forms.RowStyle(System.Windows.Forms.SizeType.Percent, 8F));
            this.tableLayoutPanel1.RowStyles.Add(new System.Windows.Forms.RowStyle(System.Windows.Forms.SizeType.Percent, 82F));
            this.tableLayoutPanel1.Size = new System.Drawing.Size(800, 418);
            this.tableLayoutPanel1.TabIndex = 0;
            // 
            // flowLayoutPanel3
            // 
            this.flowLayoutPanel3.Anchor = System.Windows.Forms.AnchorStyles.None;
            this.flowLayoutPanel3.AutoSize = true;
            this.flowLayoutPanel3.Controls.Add(this.buttonUp3);
            this.flowLayoutPanel3.Controls.Add(this.buttonDown3);
            this.flowLayoutPanel3.FlowDirection = System.Windows.Forms.FlowDirection.TopDown;
            this.flowLayoutPanel3.Location = new System.Drawing.Point(467, 200);
            this.flowLayoutPanel3.Name = "flowLayoutPanel3";
            this.flowLayoutPanel3.Size = new System.Drawing.Size(26, 92);
            this.flowLayoutPanel3.TabIndex = 0;
            // 
            // buttonUp3
            // 
            this.buttonUp3.AutoSize = true;
            this.buttonUp3.Location = new System.Drawing.Point(3, 3);
            this.buttonUp3.Name = "buttonUp3";
            this.buttonUp3.Size = new System.Drawing.Size(40, 40);
            this.buttonUp3.TabIndex = 0;
            this.buttonUp3.Text = "▲";
            this.buttonUp3.UseVisualStyleBackColor = true;
            this.buttonUp3.Click += new System.EventHandler(this.buttonUp3_Click);
            // 
            // buttonDown3
            // 
            this.buttonDown3.AutoSize = true;
            this.buttonDown3.Location = new System.Drawing.Point(3, 49);
            this.buttonDown3.Name = "buttonDown3";
            this.buttonDown3.Size = new System.Drawing.Size(40, 40);
            this.buttonDown3.TabIndex = 1;
            this.buttonDown3.Text = "▼";
            this.buttonDown3.UseVisualStyleBackColor = true;
            this.buttonDown3.Click += new System.EventHandler(this.buttonDown3_Click);
            // 
            // flowLayoutPanel2
            // 
            this.flowLayoutPanel2.Anchor = System.Windows.Forms.AnchorStyles.None;
            this.flowLayoutPanel2.AutoSize = true;
            this.flowLayoutPanel2.Controls.Add(this.buttonUp2);
            this.flowLayoutPanel2.Controls.Add(this.buttonDown2);
            this.flowLayoutPanel2.FlowDirection = System.Windows.Forms.FlowDirection.TopDown;
            this.flowLayoutPanel2.Location = new System.Drawing.Point(307, 200);
            this.flowLayoutPanel2.Name = "flowLayoutPanel2";
            this.flowLayoutPanel2.Size = new System.Drawing.Size(26, 92);
            this.flowLayoutPanel2.TabIndex = 0;
            // 
            // buttonUp2
            // 
            this.buttonUp2.AutoSize = true;
            this.buttonUp2.Location = new System.Drawing.Point(3, 3);
            this.buttonUp2.Name = "buttonUp2";
            this.buttonUp2.Size = new System.Drawing.Size(40, 40);
            this.buttonUp2.TabIndex = 0;
            this.buttonUp2.Text = "▲";
            this.buttonUp2.UseVisualStyleBackColor = true;
            this.buttonUp2.Click += new System.EventHandler(this.buttonUp2_Click);
            // 
            // buttonDown2
            // 
            this.buttonDown2.AutoSize = true;
            this.buttonDown2.Location = new System.Drawing.Point(3, 49);
            this.buttonDown2.Name = "buttonDown2";
            this.buttonDown2.Size = new System.Drawing.Size(40, 40);
            this.buttonDown2.TabIndex = 1;
            this.buttonDown2.Text = "▼";
            this.buttonDown2.UseVisualStyleBackColor = true;
            this.buttonDown2.Click += new System.EventHandler(this.buttonDown2_Click);
            // 
            // flowLayoutPanel1
            // 
            this.flowLayoutPanel1.Anchor = System.Windows.Forms.AnchorStyles.None;
            this.flowLayoutPanel1.AutoSize = true;
            this.flowLayoutPanel1.Controls.Add(this.buttonUp1);
            this.flowLayoutPanel1.Controls.Add(this.buttonDown1);
            this.flowLayoutPanel1.FlowDirection = System.Windows.Forms.FlowDirection.TopDown;
            this.flowLayoutPanel1.Location = new System.Drawing.Point(147, 200);
            this.flowLayoutPanel1.Name = "flowLayoutPanel1";
            this.flowLayoutPanel1.Size = new System.Drawing.Size(26, 92);
            this.flowLayoutPanel1.TabIndex = 2;
            // 
            // buttonUp1
            // 
            this.buttonUp1.AutoSize = true;
            this.buttonUp1.Location = new System.Drawing.Point(3, 3);
            this.buttonUp1.Name = "buttonUp1";
            this.buttonUp1.Size = new System.Drawing.Size(40, 40);
            this.buttonUp1.TabIndex = 0;
            this.buttonUp1.Text = "▲";
            this.buttonUp1.UseVisualStyleBackColor = true;
            this.buttonUp1.Click += new System.EventHandler(this.buttonUp1_Click);
            // 
            // buttonDown1
            // 
            this.buttonDown1.AutoSize = true;
            this.buttonDown1.Location = new System.Drawing.Point(3, 49);
            this.buttonDown1.Name = "buttonDown1";
            this.buttonDown1.Size = new System.Drawing.Size(40, 40);
            this.buttonDown1.TabIndex = 1;
            this.buttonDown1.Text = "▼";
            this.buttonDown1.UseVisualStyleBackColor = true;
            this.buttonDown1.Click += new System.EventHandler(this.buttonDown1_Click);
            // 
            // pictureElevator1Box
            // 
            this.pictureElevator1Box.Dock = System.Windows.Forms.DockStyle.Fill;
            this.pictureElevator1Box.Location = new System.Drawing.Point(19, 77);
            this.pictureElevator1Box.Name = "pictureElevator1Box";
            this.pictureElevator1Box.Size = new System.Drawing.Size(122, 338);
            this.pictureElevator1Box.SizeMode = System.Windows.Forms.PictureBoxSizeMode.StretchImage;
            this.pictureElevator1Box.TabIndex = 0;
            this.pictureElevator1Box.TabStop = false;
            // 
            // pictureElevator2Box
            // 
            this.pictureElevator2Box.Dock = System.Windows.Forms.DockStyle.Fill;
            this.pictureElevator2Box.Location = new System.Drawing.Point(179, 77);
            this.pictureElevator2Box.Name = "pictureElevator2Box";
            this.pictureElevator2Box.Size = new System.Drawing.Size(122, 338);
            this.pictureElevator2Box.SizeMode = System.Windows.Forms.PictureBoxSizeMode.StretchImage;
            this.pictureElevator2Box.TabIndex = 1;
            this.pictureElevator2Box.TabStop = false;
            // 
            // pictureElevator3Box
            // 
            this.pictureElevator3Box.Dock = System.Windows.Forms.DockStyle.Fill;
            this.pictureElevator3Box.Location = new System.Drawing.Point(339, 77);
            this.pictureElevator3Box.Name = "pictureElevator3Box";
            this.pictureElevator3Box.Size = new System.Drawing.Size(122, 338);
            this.pictureElevator3Box.SizeMode = System.Windows.Forms.PictureBoxSizeMode.StretchImage;
            this.pictureElevator3Box.TabIndex = 2;
            this.pictureElevator3Box.TabStop = false;
            // 
            // pictureElevator4Box
            // 
            this.pictureElevator4Box.Dock = System.Windows.Forms.DockStyle.Fill;
            this.pictureElevator4Box.Location = new System.Drawing.Point(499, 77);
            this.pictureElevator4Box.Name = "pictureElevator4Box";
            this.pictureElevator4Box.Size = new System.Drawing.Size(122, 338);
            this.pictureElevator4Box.SizeMode = System.Windows.Forms.PictureBoxSizeMode.StretchImage;
            this.pictureElevator4Box.TabIndex = 3;
            this.pictureElevator4Box.TabStop = false;
            // 
            // pictureElevator5Box
            // 
            this.pictureElevator5Box.Dock = System.Windows.Forms.DockStyle.Fill;
            this.pictureElevator5Box.Location = new System.Drawing.Point(659, 77);
            this.pictureElevator5Box.Name = "pictureElevator5Box";
            this.pictureElevator5Box.Size = new System.Drawing.Size(122, 338);
            this.pictureElevator5Box.SizeMode = System.Windows.Forms.PictureBoxSizeMode.StretchImage;
            this.pictureElevator5Box.TabIndex = 4;
            this.pictureElevator5Box.TabStop = false;
            // 
            // labelElevator1
            // 
            this.labelElevator1.AutoSize = true;
            this.labelElevator1.BackColor = System.Drawing.SystemColors.ActiveCaptionText;
            this.labelElevator1.Dock = System.Windows.Forms.DockStyle.Fill;
            this.labelElevator1.Font = new System.Drawing.Font("Snap ITC", 10.5F, System.Drawing.FontStyle.Regular, System.Drawing.GraphicsUnit.Point, ((byte)(0)));
            this.labelElevator1.ForeColor = System.Drawing.Color.FromArgb(((int)(((byte)(192)))), ((int)(((byte)(0)))), ((int)(((byte)(0)))));
            this.labelElevator1.Location = new System.Drawing.Point(19, 41);
            this.labelElevator1.Name = "labelElevator1";
            this.labelElevator1.Size = new System.Drawing.Size(122, 33);
            this.labelElevator1.TabIndex = 5;
            this.labelElevator1.Text = "1";
            this.labelElevator1.TextAlign = System.Drawing.ContentAlignment.MiddleCenter;
            // 
            // labelElevator2
            // 
            this.labelElevator2.AutoSize = true;
            this.labelElevator2.BackColor = System.Drawing.SystemColors.ActiveCaptionText;
            this.labelElevator2.Dock = System.Windows.Forms.DockStyle.Fill;
            this.labelElevator2.Font = new System.Drawing.Font("Snap ITC", 10.5F, System.Drawing.FontStyle.Regular, System.Drawing.GraphicsUnit.Point, ((byte)(0)));
            this.labelElevator2.ForeColor = System.Drawing.Color.FromArgb(((int)(((byte)(192)))), ((int)(((byte)(0)))), ((int)(((byte)(0)))));
            this.labelElevator2.Location = new System.Drawing.Point(179, 41);
            this.labelElevator2.Name = "labelElevator2";
            this.labelElevator2.Size = new System.Drawing.Size(122, 33);
            this.labelElevator2.TabIndex = 6;
            this.labelElevator2.Text = "1";
            this.labelElevator2.TextAlign = System.Drawing.ContentAlignment.MiddleCenter;
            // 
            // labelElevator3
            // 
            this.labelElevator3.AutoSize = true;
            this.labelElevator3.BackColor = System.Drawing.SystemColors.ActiveCaptionText;
            this.labelElevator3.Dock = System.Windows.Forms.DockStyle.Fill;
            this.labelElevator3.Font = new System.Drawing.Font("Snap ITC", 10.5F, System.Drawing.FontStyle.Regular, System.Drawing.GraphicsUnit.Point, ((byte)(0)));
            this.labelElevator3.ForeColor = System.Drawing.Color.FromArgb(((int)(((byte)(192)))), ((int)(((byte)(0)))), ((int)(((byte)(0)))));
            this.labelElevator3.Location = new System.Drawing.Point(339, 41);
            this.labelElevator3.Name = "labelElevator3";
            this.labelElevator3.Size = new System.Drawing.Size(122, 33);
            this.labelElevator3.TabIndex = 7;
            this.labelElevator3.Text = "1";
            this.labelElevator3.TextAlign = System.Drawing.ContentAlignment.MiddleCenter;
            // 
            // labelElevator4
            // 
            this.labelElevator4.AutoSize = true;
            this.labelElevator4.BackColor = System.Drawing.SystemColors.ActiveCaptionText;
            this.labelElevator4.Dock = System.Windows.Forms.DockStyle.Fill;
            this.labelElevator4.Font = new System.Drawing.Font("Snap ITC", 10.5F, System.Drawing.FontStyle.Regular, System.Drawing.GraphicsUnit.Point, ((byte)(0)));
            this.labelElevator4.ForeColor = System.Drawing.Color.FromArgb(((int)(((byte)(192)))), ((int)(((byte)(0)))), ((int)(((byte)(0)))));
            this.labelElevator4.Location = new System.Drawing.Point(499, 41);
            this.labelElevator4.Name = "labelElevator4";
            this.labelElevator4.Size = new System.Drawing.Size(122, 33);
            this.labelElevator4.TabIndex = 8;
            this.labelElevator4.Text = "1";
            this.labelElevator4.TextAlign = System.Drawing.ContentAlignment.MiddleCenter;
            // 
            // labelElevator5
            // 
            this.labelElevator5.AutoSize = true;
            this.labelElevator5.BackColor = System.Drawing.SystemColors.ActiveCaptionText;
            this.labelElevator5.Dock = System.Windows.Forms.DockStyle.Fill;
            this.labelElevator5.Font = new System.Drawing.Font("Snap ITC", 10.5F, System.Drawing.FontStyle.Regular, System.Drawing.GraphicsUnit.Point, ((byte)(0)));
            this.labelElevator5.ForeColor = System.Drawing.Color.FromArgb(((int)(((byte)(192)))), ((int)(((byte)(0)))), ((int)(((byte)(0)))));
            this.labelElevator5.Location = new System.Drawing.Point(659, 41);
            this.labelElevator5.Name = "labelElevator5";
            this.labelElevator5.Size = new System.Drawing.Size(122, 33);
            this.labelElevator5.TabIndex = 9;
            this.labelElevator5.Text = "1";
            this.labelElevator5.TextAlign = System.Drawing.ContentAlignment.MiddleCenter;
            // 
            // labelFloor
            // 
            this.labelFloor.AutoSize = true;
            this.labelFloor.BackColor = System.Drawing.SystemColors.ActiveCaptionText;
            this.tableLayoutPanel1.SetColumnSpan(this.labelFloor, 5);
            this.labelFloor.Dock = System.Windows.Forms.DockStyle.Fill;
            this.labelFloor.Font = new System.Drawing.Font("Snap ITC", 15F, System.Drawing.FontStyle.Regular, System.Drawing.GraphicsUnit.Point, ((byte)(0)));
            this.labelFloor.ForeColor = System.Drawing.Color.FromArgb(((int)(((byte)(192)))), ((int)(((byte)(0)))), ((int)(((byte)(0)))));
            this.labelFloor.Location = new System.Drawing.Point(179, 0);
            this.labelFloor.Name = "labelFloor";
            this.labelFloor.Size = new System.Drawing.Size(442, 41);
            this.labelFloor.TabIndex = 10;
            this.labelFloor.Text = "1";
            this.labelFloor.TextAlign = System.Drawing.ContentAlignment.MiddleCenter;
            // 
            // flowLayoutPanel4
            // 
            this.flowLayoutPanel4.Anchor = System.Windows.Forms.AnchorStyles.None;
            this.flowLayoutPanel4.AutoSize = true;
            this.flowLayoutPanel4.Controls.Add(this.buttonUp4);
            this.flowLayoutPanel4.Controls.Add(this.buttonDown4);
            this.flowLayoutPanel4.FlowDirection = System.Windows.Forms.FlowDirection.TopDown;
            this.flowLayoutPanel4.Location = new System.Drawing.Point(627, 200);
            this.flowLayoutPanel4.Name = "flowLayoutPanel4";
            this.flowLayoutPanel4.Size = new System.Drawing.Size(26, 92);
            this.flowLayoutPanel4.TabIndex = 11;
            // 
            // buttonUp4
            // 
            this.buttonUp4.AutoSize = true;
            this.buttonUp4.Location = new System.Drawing.Point(3, 3);
            this.buttonUp4.Name = "buttonUp4";
            this.buttonUp4.Size = new System.Drawing.Size(40, 40);
            this.buttonUp4.TabIndex = 0;
            this.buttonUp4.Text = "▲";
            this.buttonUp4.UseVisualStyleBackColor = true;
            this.buttonUp4.Click += new System.EventHandler(this.buttonUp4_Click);
            // 
            // buttonDown4
            // 
            this.buttonDown4.AutoSize = true;
            this.buttonDown4.Location = new System.Drawing.Point(3, 49);
            this.buttonDown4.Name = "buttonDown4";
            this.buttonDown4.Size = new System.Drawing.Size(40, 40);
            this.buttonDown4.TabIndex = 1;
            this.buttonDown4.Text = "▼";
            this.buttonDown4.UseVisualStyleBackColor = true;
            this.buttonDown4.Click += new System.EventHandler(this.buttonDown4_Click);
            // 
            // menuStrip1
            // 
            this.menuStrip1.AllowMerge = false;
            this.menuStrip1.Dock = System.Windows.Forms.DockStyle.Bottom;
            this.menuStrip1.GripMargin = new System.Windows.Forms.Padding(2, 2, 0, 2);
            this.menuStrip1.ImageScalingSize = new System.Drawing.Size(24, 24);
            this.menuStrip1.Items.AddRange(new System.Windows.Forms.ToolStripItem[] {
            this.FloorTransformMenuItem});
            this.menuStrip1.Location = new System.Drawing.Point(0, 418);
            this.menuStrip1.Name = "menuStrip1";
            this.menuStrip1.Size = new System.Drawing.Size(800, 32);
            this.menuStrip1.TabIndex = 1;
            this.menuStrip1.Text = "menuStrip1";
            // 
            // FloorTransformMenuItem
            // 
            this.FloorTransformMenuItem.DropDownItems.AddRange(new System.Windows.Forms.ToolStripItem[] {
            this.Floor16To20MenuItem,
            this.Floor11To15MenuItem,
            this.Floor6To10MenuItem,
            this.Floor1To5MenuItem});
            this.FloorTransformMenuItem.Name = "FloorTransformMenuItem";
            this.FloorTransformMenuItem.Size = new System.Drawing.Size(98, 28);
            this.FloorTransformMenuItem.Text = "切换楼层";
            // 
            // Floor16To20MenuItem
            // 
            this.Floor16To20MenuItem.DropDownItems.AddRange(new System.Windows.Forms.ToolStripItem[] {
            this.Floor16MenuItem,
            this.Floor17MenuItem,
            this.Floor18MenuItem,
            this.Floor19MenuItem,
            this.Floor20MenuItem});
            this.Floor16To20MenuItem.Name = "Floor16To20MenuItem";
            this.Floor16To20MenuItem.Size = new System.Drawing.Size(270, 34);
            this.Floor16To20MenuItem.Text = "16-20层";
            // 
            // Floor16MenuItem
            // 
            this.Floor16MenuItem.Name = "Floor16MenuItem";
            this.Floor16MenuItem.Size = new System.Drawing.Size(270, 34);
            this.Floor16MenuItem.Text = "16层";
            this.Floor16MenuItem.Click += new System.EventHandler(this.Floor16MenuItem_Click);
            // 
            // Floor17MenuItem
            // 
            this.Floor17MenuItem.Name = "Floor17MenuItem";
            this.Floor17MenuItem.Size = new System.Drawing.Size(270, 34);
            this.Floor17MenuItem.Text = "17层";
            this.Floor17MenuItem.Click += new System.EventHandler(this.Floor17MenuItem_Click);
            // 
            // Floor18MenuItem
            // 
            this.Floor18MenuItem.Name = "Floor18MenuItem";
            this.Floor18MenuItem.Size = new System.Drawing.Size(270, 34);
            this.Floor18MenuItem.Text = "18层";
            this.Floor18MenuItem.Click += new System.EventHandler(this.Floor18MenuItem_Click);
            // 
            // Floor19MenuItem
            // 
            this.Floor19MenuItem.Name = "Floor19MenuItem";
            this.Floor19MenuItem.Size = new System.Drawing.Size(270, 34);
            this.Floor19MenuItem.Text = "19层";
            this.Floor19MenuItem.Click += new System.EventHandler(this.Floor19MenuItem_Click);
            // 
            // Floor20MenuItem
            // 
            this.Floor20MenuItem.Name = "Floor20MenuItem";
            this.Floor20MenuItem.Size = new System.Drawing.Size(270, 34);
            this.Floor20MenuItem.Text = "20层";
            this.Floor20MenuItem.Click += new System.EventHandler(this.Floor20MenuItem_Click);
            // 
            // Floor11To15MenuItem
            // 
            this.Floor11To15MenuItem.DropDownItems.AddRange(new System.Windows.Forms.ToolStripItem[] {
            this.Floor11MenuItem,
            this.Floor12MenuItem,
            this.Floor13MenuItem,
            this.Floor14MenuItem,
            this.Floor15MenuItem});
            this.Floor11To15MenuItem.Name = "Floor11To15MenuItem";
            this.Floor11To15MenuItem.Size = new System.Drawing.Size(270, 34);
            this.Floor11To15MenuItem.Text = "11-15层";
            // 
            // Floor11MenuItem
            // 
            this.Floor11MenuItem.Name = "Floor11MenuItem";
            this.Floor11MenuItem.Size = new System.Drawing.Size(150, 34);
            this.Floor11MenuItem.Text = "11层";
            this.Floor11MenuItem.Click += new System.EventHandler(this.Floor11MenuItem_Click);
            // 
            // Floor12MenuItem
            // 
            this.Floor12MenuItem.Name = "Floor12MenuItem";
            this.Floor12MenuItem.Size = new System.Drawing.Size(150, 34);
            this.Floor12MenuItem.Text = "12层";
            this.Floor12MenuItem.Click += new System.EventHandler(this.Floor12MenuItem_Click);
            // 
            // Floor13MenuItem
            // 
            this.Floor13MenuItem.Name = "Floor13MenuItem";
            this.Floor13MenuItem.Size = new System.Drawing.Size(150, 34);
            this.Floor13MenuItem.Text = "13层";
            this.Floor13MenuItem.Click += new System.EventHandler(this.Floor13MenuItem_Click);
            // 
            // Floor14MenuItem
            // 
            this.Floor14MenuItem.Name = "Floor14MenuItem";
            this.Floor14MenuItem.Size = new System.Drawing.Size(150, 34);
            this.Floor14MenuItem.Text = "14层";
            this.Floor14MenuItem.Click += new System.EventHandler(this.Floor14MenuItem_Click);
            // 
            // Floor15MenuItem
            // 
            this.Floor15MenuItem.Name = "Floor15MenuItem";
            this.Floor15MenuItem.Size = new System.Drawing.Size(150, 34);
            this.Floor15MenuItem.Text = "15层";
            this.Floor15MenuItem.Click += new System.EventHandler(this.Floor15MenuItem_Click);
            // 
            // Floor6To10MenuItem
            // 
            this.Floor6To10MenuItem.DropDownItems.AddRange(new System.Windows.Forms.ToolStripItem[] {
            this.Floor6MenuItem,
            this.Floor7MenuItem,
            this.Floor8MenuItem,
            this.Floor9MenuItem,
            this.Floor10MenuItem});
            this.Floor6To10MenuItem.Name = "Floor6To10MenuItem";
            this.Floor6To10MenuItem.Size = new System.Drawing.Size(270, 34);
            this.Floor6To10MenuItem.Text = "6-10层";
            // 
            // Floor6MenuItem
            // 
            this.Floor6MenuItem.Name = "Floor6MenuItem";
            this.Floor6MenuItem.Size = new System.Drawing.Size(150, 34);
            this.Floor6MenuItem.Text = "6层";
            this.Floor6MenuItem.Click += new System.EventHandler(this.Floor6MenuItem_Click);
            // 
            // Floor7MenuItem
            // 
            this.Floor7MenuItem.Name = "Floor7MenuItem";
            this.Floor7MenuItem.Size = new System.Drawing.Size(150, 34);
            this.Floor7MenuItem.Text = "7层";
            this.Floor7MenuItem.Click += new System.EventHandler(this.Floor7MenuItem_Click);
            // 
            // Floor8MenuItem
            // 
            this.Floor8MenuItem.Name = "Floor8MenuItem";
            this.Floor8MenuItem.Size = new System.Drawing.Size(150, 34);
            this.Floor8MenuItem.Text = "8层";
            this.Floor8MenuItem.Click += new System.EventHandler(this.Floor8MenuItem_Click);
            // 
            // Floor9MenuItem
            // 
            this.Floor9MenuItem.Name = "Floor9MenuItem";
            this.Floor9MenuItem.Size = new System.Drawing.Size(150, 34);
            this.Floor9MenuItem.Text = "9层";
            this.Floor9MenuItem.Click += new System.EventHandler(this.Floor9MenuItem_Click);
            // 
            // Floor10MenuItem
            // 
            this.Floor10MenuItem.Name = "Floor10MenuItem";
            this.Floor10MenuItem.Size = new System.Drawing.Size(150, 34);
            this.Floor10MenuItem.Text = "10层";
            this.Floor10MenuItem.Click += new System.EventHandler(this.Floor10MenuItem_Click);
            // 
            // Floor1To5MenuItem
            // 
            this.Floor1To5MenuItem.DropDownItems.AddRange(new System.Windows.Forms.ToolStripItem[] {
            this.Floor1MenuItem,
            this.Floor2MenuItem,
            this.Floor3MenuItem,
            this.Floor4MenuItem,
            this.Floor5MenuItem});
            this.Floor1To5MenuItem.Name = "Floor1To5MenuItem";
            this.Floor1To5MenuItem.Size = new System.Drawing.Size(270, 34);
            this.Floor1To5MenuItem.Text = "1-5层";
            // 
            // Floor1MenuItem
            // 
            this.Floor1MenuItem.Name = "Floor1MenuItem";
            this.Floor1MenuItem.Size = new System.Drawing.Size(139, 34);
            this.Floor1MenuItem.Text = "1层";
            this.Floor1MenuItem.Click += new System.EventHandler(this.Floor1MenuItem_Click);
            // 
            // Floor2MenuItem
            // 
            this.Floor2MenuItem.Name = "Floor2MenuItem";
            this.Floor2MenuItem.Size = new System.Drawing.Size(139, 34);
            this.Floor2MenuItem.Text = "2层";
            this.Floor2MenuItem.Click += new System.EventHandler(this.Floor2MenuItem_Click);
            // 
            // Floor3MenuItem
            // 
            this.Floor3MenuItem.Name = "Floor3MenuItem";
            this.Floor3MenuItem.Size = new System.Drawing.Size(139, 34);
            this.Floor3MenuItem.Text = "3层";
            this.Floor3MenuItem.Click += new System.EventHandler(this.Floor3MenuItem_Click);
            // 
            // Floor4MenuItem
            // 
            this.Floor4MenuItem.Name = "Floor4MenuItem";
            this.Floor4MenuItem.Size = new System.Drawing.Size(139, 34);
            this.Floor4MenuItem.Text = "4层";
            this.Floor4MenuItem.Click += new System.EventHandler(this.Floor4MenuItem_Click);
            // 
            // Floor5MenuItem
            // 
            this.Floor5MenuItem.Name = "Floor5MenuItem";
            this.Floor5MenuItem.Size = new System.Drawing.Size(139, 34);
            this.Floor5MenuItem.Text = "5层";
            this.Floor5MenuItem.Click += new System.EventHandler(this.Floor5MenuItem_Click);
            // 
            // ElevatorOuterForm
            // 
            this.AutoScaleDimensions = new System.Drawing.SizeF(9F, 18F);
            this.AutoScaleMode = System.Windows.Forms.AutoScaleMode.Font;
            this.ClientSize = new System.Drawing.Size(800, 450);
            this.Controls.Add(this.tableLayoutPanel1);
            this.Controls.Add(this.menuStrip1);
            this.MainMenuStrip = this.menuStrip1;
            this.Name = "ElevatorOuterForm";
            this.Text = "楼道监控";
            this.tableLayoutPanel1.ResumeLayout(false);
            this.tableLayoutPanel1.PerformLayout();
            this.flowLayoutPanel3.ResumeLayout(false);
            this.flowLayoutPanel3.PerformLayout();
            this.flowLayoutPanel2.ResumeLayout(false);
            this.flowLayoutPanel2.PerformLayout();
            this.flowLayoutPanel1.ResumeLayout(false);
            this.flowLayoutPanel1.PerformLayout();
            ((System.ComponentModel.ISupportInitialize)(this.pictureElevator1Box)).EndInit();
            ((System.ComponentModel.ISupportInitialize)(this.pictureElevator2Box)).EndInit();
            ((System.ComponentModel.ISupportInitialize)(this.pictureElevator3Box)).EndInit();
            ((System.ComponentModel.ISupportInitialize)(this.pictureElevator4Box)).EndInit();
            ((System.ComponentModel.ISupportInitialize)(this.pictureElevator5Box)).EndInit();
            this.flowLayoutPanel4.ResumeLayout(false);
            this.flowLayoutPanel4.PerformLayout();
            this.menuStrip1.ResumeLayout(false);
            this.menuStrip1.PerformLayout();
            this.ResumeLayout(false);
            this.PerformLayout();

        }

        #endregion

        private System.Windows.Forms.TableLayoutPanel tableLayoutPanel1;
        private System.Windows.Forms.MenuStrip menuStrip1;
        private System.Windows.Forms.ToolStripMenuItem FloorTransformMenuItem;
        private System.Windows.Forms.PictureBox pictureElevator1Box;
        private System.Windows.Forms.PictureBox pictureElevator2Box;
        private System.Windows.Forms.PictureBox pictureElevator3Box;
        private System.Windows.Forms.PictureBox pictureElevator4Box;
        private System.Windows.Forms.PictureBox pictureElevator5Box;
        private System.Windows.Forms.Label labelElevator1;
        private System.Windows.Forms.Label labelElevator2;
        private System.Windows.Forms.Label labelElevator3;
        private System.Windows.Forms.Label labelElevator4;
        private System.Windows.Forms.Label labelElevator5;
        private System.Windows.Forms.Label labelFloor;
        private System.Windows.Forms.FlowLayoutPanel flowLayoutPanel1;
        private System.Windows.Forms.FlowLayoutPanel flowLayoutPanel3;
        private System.Windows.Forms.FlowLayoutPanel flowLayoutPanel2;
        private System.Windows.Forms.Button buttonUp1;
        private System.Windows.Forms.Button buttonDown1;
        private System.Windows.Forms.FlowLayoutPanel flowLayoutPanel4;
        private System.Windows.Forms.Button buttonUp3;
        private System.Windows.Forms.Button buttonDown3;
        private System.Windows.Forms.Button buttonUp2;
        private System.Windows.Forms.Button buttonDown2;
        private System.Windows.Forms.Button buttonUp4;
        private System.Windows.Forms.Button buttonDown4;
        private System.Windows.Forms.ToolStripMenuItem Floor16To20MenuItem;
        private System.Windows.Forms.ToolStripMenuItem Floor11To15MenuItem;
        private System.Windows.Forms.ToolStripMenuItem Floor11MenuItem;
        private System.Windows.Forms.ToolStripMenuItem Floor12MenuItem;
        private System.Windows.Forms.ToolStripMenuItem Floor13MenuItem;
        private System.Windows.Forms.ToolStripMenuItem Floor14MenuItem;
        private System.Windows.Forms.ToolStripMenuItem Floor15MenuItem;
        private System.Windows.Forms.ToolStripMenuItem Floor6To10MenuItem;
        private System.Windows.Forms.ToolStripMenuItem Floor6MenuItem;
        private System.Windows.Forms.ToolStripMenuItem Floor7MenuItem;
        private System.Windows.Forms.ToolStripMenuItem Floor8MenuItem;
        private System.Windows.Forms.ToolStripMenuItem Floor9MenuItem;
        private System.Windows.Forms.ToolStripMenuItem Floor10MenuItem;
        private System.Windows.Forms.ToolStripMenuItem Floor1To5MenuItem;
        private System.Windows.Forms.ToolStripMenuItem Floor1MenuItem;
        private System.Windows.Forms.ToolStripMenuItem Floor2MenuItem;
        private System.Windows.Forms.ToolStripMenuItem Floor3MenuItem;
        private System.Windows.Forms.ToolStripMenuItem Floor4MenuItem;
        private System.Windows.Forms.ToolStripMenuItem Floor5MenuItem;
        private System.Windows.Forms.ToolStripMenuItem Floor16MenuItem;
        private System.Windows.Forms.ToolStripMenuItem Floor17MenuItem;
        private System.Windows.Forms.ToolStripMenuItem Floor18MenuItem;
        private System.Windows.Forms.ToolStripMenuItem Floor19MenuItem;
        private System.Windows.Forms.ToolStripMenuItem Floor20MenuItem;
    }
}