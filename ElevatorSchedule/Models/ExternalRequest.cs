using System;
using System.Collections.Generic;
using System.Linq;
using System.Text;
using System.Threading.Tasks;

namespace ElevatorSchedule.Models
{
    internal class ExternalRequest
    {
        public Guid Id { get; } = Guid.NewGuid();
        public Floor RequestFloor { get; }
        public ExternalRequest(Floor floor)
        {
            RequestFloor = floor;
        }
    }
}
