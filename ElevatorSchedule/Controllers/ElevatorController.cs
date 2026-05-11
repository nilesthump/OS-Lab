using ElevatorSchedule.Models;
using System;
using System.Collections.Generic;
using System.Deployment.Application;
using System.Drawing;
using System.Linq;
using System.Runtime.CompilerServices;
using System.Security.Cryptography;
using System.Text;
using System.Threading;
using System.Threading.Tasks;

namespace ElevatorSchedule.Controllers
{
    internal static class ElevatorController
    {
        internal static List<Elevator> elevators;
        internal static List<Floor> floors;
        internal static List<CancellationTokenSource> cancellationTokenSources;
        internal static AutoResetEvent autoResetEventIn;
        internal static AutoResetEvent autoResetEventOut;
        internal static int delayTime = 5000;
        internal static void RunAsync(
            this Elevator elevator,
            CancellationToken cancellationToken)
        {
            while (!cancellationToken.IsCancellationRequested)
            {
                int? nextFloor = null;
                Status moveStatus = Status.Idle;
                bool statusReversed = false;
                bool reversedNoLoad = false;

                lock (elevator.LockObj)
                {
                    if (elevator.UpStairs.Count == 0 && elevator.DownStairs.Count == 0)
                    {
                        if (elevator.ElevatorStatus != Status.Idle)
                        {
                            if (DateTime.UtcNow - elevator.LastStatusSetTime > TimeSpan.FromMilliseconds(delayTime))
                            {
                                elevator.ElevatorStatus = Status.Idle;
                            }
                        }
                    }
                    else
                    {
                        if (elevator.UpStairs.Contains(elevator.CurrentFloor)
                            && elevator.ElevatorStatus == Status.Up)
                        {
                            moveStatus = Status.Up;
                            nextFloor = elevator.CurrentFloor;
                        }
                        else if (elevator.DownStairs.Contains(elevator.CurrentFloor)
                            && elevator.ElevatorStatus == Status.Down)
                        {
                            moveStatus = Status.Down;
                            nextFloor = elevator.CurrentFloor;
                        }
                        else
                        {
                            Status oldStatus = elevator.ElevatorStatus;
                            if ((oldStatus == Status.Up || oldStatus == Status.Idle)
                                && elevator.UpStairs.Any(t => t >= elevator.CurrentFloor))
                            {
                                moveStatus = oldStatus;
                                elevator.ElevatorStatus = Status.Up;
                                nextFloor = elevator.UpStairs.Where(t => t >= elevator.CurrentFloor).Min();
                            }
                            else if ((oldStatus == Status.Down || oldStatus == Status.Idle)
                                && elevator.DownStairs.Any(t => t <= elevator.CurrentFloor))
                            {
                                moveStatus = oldStatus;
                                elevator.ElevatorStatus = Status.Down;
                                nextFloor = elevator.DownStairs.Where(t => t <= elevator.CurrentFloor).Max();
                            }
                            else if (elevator.UpStairs.Any(t => t <= elevator.CurrentFloor))
                            {
                                moveStatus = Status.Down;
                                elevator.ElevatorStatus = Status.Down;
                                nextFloor = elevator.UpStairs.Min();
                                reversedNoLoad = true;
                            }
                            else if (elevator.DownStairs.Any(t => t >= elevator.CurrentFloor))
                            {
                                moveStatus = Status.Up;
                                elevator.ElevatorStatus = Status.Up;
                                nextFloor = elevator.DownStairs.Max();
                                reversedNoLoad = true;
                            }
                            else
                            {
                                if (elevator.UpStairs.Any(t => t > elevator.CurrentFloor))
                                {
                                    elevator.ElevatorStatus = Status.Up;
                                    moveStatus = Status.Up;
                                    nextFloor = elevator.UpStairs.Where(t => t > elevator.CurrentFloor).Min();
                                }
                                else if (elevator.DownStairs.Any(t => t < elevator.CurrentFloor))
                                {
                                    elevator.ElevatorStatus = Status.Down;
                                    moveStatus = Status.Down;
                                    nextFloor = elevator.DownStairs.Where(t => t < elevator.CurrentFloor).Max();
                                }
                            }
                            if (oldStatus != elevator.ElevatorStatus && oldStatus != Status.Idle)
                            {
                                statusReversed = true;
                            }
                            autoResetEventIn.Set();
                            autoResetEventOut.Set();
                        }
                    }
                }

                if (statusReversed)
                {
                    SystemController.TriggerReassignment();
                }

                if (moveStatus == Status.Idle)
                {
                    Thread.Sleep(200);
                    continue;
                }

                if (nextFloor == elevator.CurrentFloor)
                {
                    lock (elevator.LockObj)
                    {
                        bool hadInternal = elevator.ElevatorStatus == Status.Up
                            && elevator.InternalUpStairs.Remove(elevator.CurrentFloor)
                            ||
                            elevator.ElevatorStatus == Status.Down
                            && elevator.InternalDownStairs.Remove(elevator.CurrentFloor);
                        if (hadInternal)
                        {
                            elevator.InternalStatusMap.Remove(elevator.CurrentFloor);
                        }

                        bool hadExternal = moveStatus == Status.Up
                            && elevator.ExternalUpStairs.Remove(elevator.CurrentFloor)
                            ||
                            moveStatus == Status.Down
                            && elevator.ExternalDownStairs.Remove(elevator.CurrentFloor)
                            ||
                            reversedNoLoad && (
                            elevator.ElevatorStatus == Status.Up
                            && elevator.ExternalDownStairs.Remove(elevator.CurrentFloor)
                            ||
                            elevator.ElevatorStatus == Status.Down
                            && elevator.ExternalUpStairs.Remove(elevator.CurrentFloor));
                        if (elevator.ExternalStatusMap.TryGetValue(elevator.CurrentFloor, out Status externalStatus))
                        {
                            if (externalStatus == Status.UpAndDown)
                            {
                                elevator.ExternalStatusMap[elevator.CurrentFloor] = 3 - elevator.ElevatorStatus;
                            }
                            else
                            {
                                elevator.ExternalStatusMap.Remove(elevator.CurrentFloor);
                            }
                            elevator.LastStatusSetTime = DateTime.UtcNow;
                        }
                        if (!elevator.InternalUpStairs.Contains(elevator.CurrentFloor)
                            && !elevator.ExternalUpStairs.Contains(elevator.CurrentFloor))
                        {
                            elevator.UpStairs.Remove(elevator.CurrentFloor);
                        }
                        if (!elevator.InternalDownStairs.Contains(elevator.CurrentFloor)
                            && !elevator.ExternalDownStairs.Contains(elevator.CurrentFloor))
                        {
                            elevator.DownStairs.Remove(elevator.CurrentFloor);
                        }
                        if (reversedNoLoad && (
                            elevator.ElevatorStatus == Status.Up
                            && !elevator.UpStairs.Any(t => t > elevator.CurrentFloor)
                            ||
                            elevator.ElevatorStatus == Status.Down
                            && !elevator.DownStairs.Any(t => t < elevator.CurrentFloor)))
                        {
                            elevator.ElevatorStatus = 3 - elevator.ElevatorStatus;
                            moveStatus = elevator.ElevatorStatus;
                        }
                        if (hadExternal)
                        {
                            SystemController.ServiceCompleted(elevator.CurrentFloor, moveStatus);
                            if (floors[elevator.CurrentFloor - 1].FloorStatus == moveStatus)
                            {
                                floors[elevator.CurrentFloor - 1].FloorStatus = Status.Idle;
                            }
                            else if (floors[elevator.CurrentFloor - 1].FloorStatus == Status.UpAndDown)
                            {
                                floors[elevator.CurrentFloor - 1].FloorStatus = 3 - moveStatus;
                            }
                        }
                    }
                    elevator.ElevatorDoorStatus = DoorStatus.Open;
                    autoResetEventIn.Set();
                    autoResetEventOut.Set();
                    Thread.Sleep(delayTime);
                    elevator.ElevatorDoorStatus = DoorStatus.Closed;
                    autoResetEventIn.Set();
                    autoResetEventOut.Set();
                    continue;
                }

                Thread.Sleep(delayTime);
                lock (elevator.LockObj)
                {
                    elevator.CurrentFloor += (moveStatus == Status.Up ? 1 : -1);
                }
                autoResetEventIn.Set();
                autoResetEventOut.Set();

                lock (elevator.LockObj)
                {
                    bool arrived = false;
                    if (moveStatus == Status.Up &&
                        elevator.UpStairs.Contains(elevator.CurrentFloor)
                        ||
                        moveStatus == Status.Down &&
                        elevator.DownStairs.Contains(elevator.CurrentFloor)
                        || nextFloor == elevator.CurrentFloor)
                    {
                        arrived = true;
                    }

                    if (arrived)
                    {
                        bool hadInternal = moveStatus == Status.Up
                            && elevator.InternalUpStairs.Remove(elevator.CurrentFloor)
                            ||
                            moveStatus == Status.Down
                            && elevator.InternalDownStairs.Remove(elevator.CurrentFloor);
                        if (hadInternal)
                        {
                            elevator.InternalStatusMap.Remove(elevator.CurrentFloor);
                        }
                        bool hadExternal = moveStatus == Status.Up
                            && elevator.ExternalUpStairs.Remove(elevator.CurrentFloor)
                            || 
                            moveStatus == Status.Down
                            && elevator.ExternalDownStairs.Remove(elevator.CurrentFloor)
                            ||
                            reversedNoLoad && elevator.CurrentFloor == nextFloor
                            && (elevator.ElevatorStatus == Status.Up
                            && elevator.ExternalDownStairs.Remove(elevator.CurrentFloor)
                            ||
                            elevator.ElevatorStatus == Status.Down
                            && elevator.ExternalUpStairs.Remove(elevator.CurrentFloor));
                        if (elevator.ExternalStatusMap.TryGetValue(elevator.CurrentFloor, out Status externalStatus))
                        {
                            if (externalStatus == Status.UpAndDown)
                            {
                                elevator.ExternalStatusMap[elevator.CurrentFloor] = 3 - elevator.ElevatorStatus;
                            }
                            else
                            {
                                elevator.ExternalStatusMap.Remove(elevator.CurrentFloor);
                            }
                            elevator.LastStatusSetTime = DateTime.UtcNow;

                        }

                        if (!elevator.InternalUpStairs.Contains(elevator.CurrentFloor)
                            && !elevator.ExternalUpStairs.Contains(elevator.CurrentFloor))
                        {
                            elevator.UpStairs.Remove(elevator.CurrentFloor);
                        }
                        if (!elevator.InternalDownStairs.Contains(elevator.CurrentFloor)
                            && !elevator.ExternalDownStairs.Contains(elevator.CurrentFloor))
                        {
                            elevator.DownStairs.Remove(elevator.CurrentFloor);
                        }


                        if (reversedNoLoad && elevator.CurrentFloor == nextFloor && (
                            elevator.ElevatorStatus == Status.Up
                            && !elevator.UpStairs.Any(t => t > elevator.CurrentFloor)
                            ||
                            elevator.ElevatorStatus == Status.Down
                            && !elevator.DownStairs.Any(t => t < elevator.CurrentFloor)))
                        {
                            elevator.ElevatorStatus = 3 - elevator.ElevatorStatus;
                            moveStatus = elevator.ElevatorStatus;
                        }
                        if (hadExternal)
                        {
                            SystemController.ServiceCompleted(elevator.CurrentFloor, moveStatus);
                            if (floors[elevator.CurrentFloor - 1].FloorStatus == moveStatus)
                            {
                                floors[elevator.CurrentFloor - 1].FloorStatus = Status.Idle;
                            }
                            else if (floors[elevator.CurrentFloor - 1].FloorStatus == Status.UpAndDown)
                            {
                                floors[elevator.CurrentFloor - 1].FloorStatus = 3 - moveStatus;
                            }
                        }
                        elevator.ElevatorDoorStatus = DoorStatus.Open;
                        autoResetEventIn.Set();
                        autoResetEventOut.Set();
                        Thread.Sleep(delayTime);
                        elevator.ElevatorDoorStatus = DoorStatus.Closed;
                        autoResetEventIn.Set();
                        autoResetEventOut.Set();
                    }
                }
            }
        }

        public static bool ChangeInternalRequest(this Elevator elevator, int floorId)
        {
            lock (elevator.LockObj)
            {
                if (floorId == elevator.CurrentFloor)
                {
                    return false;
                }
                if (elevator.InternalStatusMap.TryGetValue(floorId, out Status status))
                {
                    elevator.InternalStatusMap.Remove(floorId);
                    if (status == Status.Up)
                    {
                        elevator.InternalUpStairs.Remove(floorId);
                        if (!elevator.ExternalUpStairs.Contains(floorId))
                        {
                            elevator.UpStairs.Remove(floorId);
                        }
                    }
                    else
                    {
                        elevator.InternalDownStairs.Remove(floorId);
                        if (!elevator.ExternalDownStairs.Contains(floorId))
                        {
                            elevator.DownStairs.Remove(floorId);
                        }
                    }
                    SystemController.TriggerReassignment();
                }
                else
                {
                    Status newStatus = floorId > elevator.CurrentFloor ? Status.Up : Status.Down;
                    elevator.InternalStatusMap[floorId] = newStatus;
                    if (newStatus == Status.Up)
                    {
                        elevator.InternalUpStairs.Add(floorId);
                        if (!elevator.ExternalDownStairs.Contains(floorId))
                        {
                            elevator.UpStairs.Add(floorId);
                        }
                    }
                    else
                    {
                        elevator.InternalDownStairs.Add(floorId);
                        if (!elevator.ExternalDownStairs.Contains(floorId))
                        {
                            elevator.DownStairs.Add(floorId);
                        }
                    }
                }
            }
            return true;
        }
    }
}
