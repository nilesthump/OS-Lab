using System;
using System.Collections.Generic;
using System.Linq;
using System.Text;
using System.Threading.Tasks;

namespace ElevatorSchedule.Models
{
    public enum Status
    {
        Idle,
        Up,
        Down,
        UpAndDown
    }

    public enum DoorStatus
    {
        Open,
        Closed
    }
}
