using System;
using System.Collections.Generic;
using System.Linq;
using System.Text;
using System.Threading.Tasks;
using Priority_Queue;

namespace ElevatorSchedule.Models
{
    internal class Elevator
    {
        public int Id { get; }

        public static readonly int MaxFloor = 20;

        public int CurrentFloor { get; set; } = 1;

        public Status ElevatorStatus { get; set; } = Status.Idle;
        public readonly object LockObj = new object();

        public DoorStatus ElevatorDoorStatus { get; set; } = DoorStatus.Closed;
        public DateTime LastStatusSetTime = DateTime.UtcNow;
        public volatile bool IsFatal = false;

        public readonly SortedSet<int> InternalUpStairs = new SortedSet<int>();
        public readonly SortedSet<int> InternalDownStairs = new SortedSet<int>();
        public readonly Dictionary<int, Status> InternalStatusMap = new Dictionary<int, Status>();

        public readonly HashSet<int> ExternalUpStairs = new HashSet<int>();
        public readonly HashSet<int> ExternalDownStairs = new HashSet<int>();
        public readonly Dictionary<int, Status> ExternalStatusMap = new Dictionary<int, Status>();
        public readonly HashSet<Guid> ExternalRequestIds = new HashSet<Guid>();

        public SortedSet<int> UpStairs = new SortedSet<int>();
        public SortedSet<int> DownStairs = new SortedSet<int>();

        public Elevator(int id)
        {
            Id = id;
        }
    }
}
