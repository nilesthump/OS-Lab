using System;
using System.Collections.Generic;
using System.Linq;
using System.Text;
using System.Threading.Tasks;

namespace ElevatorSchedule.Models
{
    internal class Floor
    {
        public int Id { get; }

        public Status FloorStatus { get; set; } = Status.Idle;

        public Floor(int id) 
        {
            Id = id;
        }
    }
}
