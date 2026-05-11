using System;
using System.Collections.Concurrent;
using System.Collections.Generic;
using System.Linq;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
using System.Windows.Forms;
using ElevatorSchedule.Models;

namespace ElevatorSchedule.Controllers
{
    internal static class SystemController
    {
        public static readonly List<AutoResetEvent> autoResetEvents = new List<AutoResetEvent>();
        public static readonly List<Thread> elevatorWorkThreads = new List<Thread>();

        public static readonly ConcurrentQueue<ExternalRequest> incomingQueue 
            = new ConcurrentQueue<ExternalRequest>();
        public static readonly ConcurrentDictionary<Guid, ExternalRequest> activeRequests 
            = new ConcurrentDictionary<Guid, ExternalRequest>();
        public static readonly ConcurrentDictionary<Guid, int> requestAssignment
            = new ConcurrentDictionary<Guid, int>();

        public static CancellationTokenSource cancellationTokenSource = new CancellationTokenSource();

        public static void AddExternalRequest(Floor floor)
        {
            var request = new ExternalRequest(floor);
            activeRequests[request.Id] = request;
            incomingQueue.Enqueue(request);
        }

        public static ExternalRequest GetActiveRequest(Guid id)
        {
            activeRequests.TryGetValue(id, out var request);
            return request;
        }

        public static void ReassignRequest(Guid requestId, int newElevatorId)
        {
            if (!activeRequests.ContainsKey(requestId))
            {
                return;
            }

            requestAssignment[requestId] = newElevatorId;
            var elevator = ElevatorController.elevators.FirstOrDefault(e => e.Id == newElevatorId);
            var request = activeRequests[requestId];
            if (elevator != null && request != null)
            {
                elevator.AddExternalRequest(requestId, request.RequestFloor);
            }
        }

        public static void ServiceCompleted(int floorId, Status status)
        {
            var toRemove = activeRequests.Where(kv => kv.Value.RequestFloor.Id == floorId
            && kv.Value.RequestFloor.FloorStatus == status)
                .Select(kv => kv.Key).ToList();
            foreach (var id in toRemove)
            {
                activeRequests.TryRemove(id, out _);
                requestAssignment.TryRemove(id, out _);
            }
        }

        public static void TriggerReassignment()
        {
            foreach (var elevator in ElevatorController.elevators)
            {
                elevator?.ReleaseUnservedRequests();
            }
        }

        public static void Dispatch(ExternalRequest request)
        {
            Elevator bestElevator = null;
            int minCost = int.MaxValue;
            foreach (var elevator in ElevatorController.elevators)
            {
                if(elevator.IsFatal)
                {
                    continue;
                }
                int cost = elevator.EstimateCost((request.RequestFloor.Id, request.RequestFloor.FloorStatus));
                if (cost < minCost)
                {
                    minCost = cost;
                    bestElevator = elevator;
                }
            }
            if (bestElevator != null)
            {
                requestAssignment[request.Id] = bestElevator.Id;
                bestElevator.AddExternalRequest(request.Id, request.RequestFloor);
            }
        }

        public static async Task ProcessElevatorRequestsAsync()
        {
            while (!cancellationTokenSource.Token.IsCancellationRequested)
            {
                while (incomingQueue.TryDequeue(out var request))
                {
                    Dispatch(request);
                }
                await Task.Delay(100, cancellationTokenSource.Token);
            }

            //    while (true)
            //    {
            //        if (elevatorRequests.Count > 0)
            //        {
            //            var request = elevatorRequests.Dequeue();

            //            RequestAllocation(request, out int elevatorIndex);
            //            if (request.Item2 == Status.Up)
            //            {
            //                ElevatorController.elevators[elevatorIndex].UpStairs.Enqueue(request.Item1, request.Item1);
            //            }
            //            else if(request.Item2 == Status.Down)
            //            {
            //                ElevatorController.elevators[elevatorIndex].DownStairs.Enqueue(request.Item1, 20 - request.Item1);
            //            }
            //            if (ElevatorController.elevators[elevatorIndex].ElevatorStatus == Status.Idle)
            //            {
            //                ElevatorController.elevators[elevatorIndex].ElevatorStatus = request.Item2;
            //                autoResetEvents[elevatorIndex].Set();
            //                ElevatorController.autoResetEventIn.Set();
            //                ElevatorController.autoResetEventOut.Set();
            //            }
            //        }
            //        await Task.Delay(100); // Adjust the delay as needed
            //    }
        }

        public static int EstimateCost(this Elevator elevator, (int, Status) request)
        {
            lock (elevator.LockObj)
            {
                if (elevator.ElevatorStatus == Status.Idle)
                {
                    return Math.Abs(elevator.CurrentFloor - request.Item1) * ElevatorController.delayTime
                        + ElevatorController.delayTime;
                }

                if (request.Item2 == elevator.ElevatorStatus)
                {
                    bool ahead = (elevator.ElevatorStatus == Status.Up
                        && request.Item1 >= elevator.CurrentFloor)
                        ||
                        (elevator.ElevatorStatus == Status.Down
                        && request.Item1 <= elevator.CurrentFloor);

                    if (ahead)
                    {
                        int furthest = (elevator.ElevatorStatus == Status.Up
                            ? (elevator.UpStairs.Any() ? elevator.UpStairs.Max : elevator.CurrentFloor)
                            : (elevator.DownStairs.Any() ? elevator.DownStairs.Min : elevator.CurrentFloor));

                        bool within = (elevator.ElevatorStatus == Status.Up
                            && request.Item1 <= furthest)
                            ||
                            (elevator.ElevatorStatus == Status.Down
                            && request.Item1 >= furthest);

                        if (within)
                        {
                            int stops = (elevator.ElevatorStatus == Status.Up
                                ? elevator.UpStairs.Count(t =>
                                t >= elevator.CurrentFloor
                                && t <= request.Item1)
                                : elevator.DownStairs.Count(t =>
                                t <= elevator.CurrentFloor
                                && t >= request.Item1));

                            return stops * ElevatorController.delayTime;
                        }
                        else
                        {
                            int extension = Math.Abs(request.Item1 - furthest);
                            int stops = (elevator.ElevatorStatus == Status.Up
                                ? elevator.UpStairs.Count(t => t >= elevator.CurrentFloor)
                                : elevator.DownStairs.Count(t => t <= elevator.CurrentFloor));
                            return (extension + stops) * ElevatorController.delayTime;
                        }
                    }
                }

                int furthestNow = (elevator.ElevatorStatus == Status.Up
                    ? (elevator.UpStairs.Any() ? elevator.UpStairs.Max : elevator.CurrentFloor)
                    : (elevator.DownStairs.Any() ? elevator.DownStairs.Min : elevator.CurrentFloor));
                int toEnd = Math.Abs(furthestNow - elevator.CurrentFloor);
                int fromEndToRequest = Math.Abs(furthestNow - request.Item1);
                int totalStops = elevator.UpStairs.Count + elevator.DownStairs.Count;
                return (toEnd + fromEndToRequest + totalStops) * ElevatorController.delayTime;
            }
        }

        public static void RequestAllocation((int, Status) request, out int index)
        {
            // Implement the logic to allocate an elevator based on the request
            // This could involve checking the current status of each elevator and determining which one is best suited to handle the request
            index = 0;
            int minScore = int.MaxValue;
            for (int i = 0; i < ElevatorController.elevators.Count; ++i)
            {
                // Implement logic to determine the best elevator
                int score = ElevatorController.elevators[i].EstimateCost(request);
                if (score < minScore && 
                    (elevatorWorkThreads[i].ThreadState == ThreadState.Running
                    || elevatorWorkThreads[i].ThreadState == ThreadState.WaitSleepJoin))
                {
                    minScore = score;
                    index = i;
                }
            }
        }

        public static void AddExternalRequest(
            this Elevator elevator,
            Guid requestId,
            Floor requestFloor)
        {
            lock (elevator.LockObj)
            {
                elevator.ExternalRequestIds.Add(requestId);
                if (elevator.ExternalStatusMap.ContainsKey(requestFloor.Id))
                {
                    elevator.ExternalStatusMap[requestFloor.Id] = Status.UpAndDown;
                }
                else
                {
                    elevator.ExternalStatusMap[requestFloor.Id] = requestFloor.FloorStatus;
                }
                if (requestFloor.FloorStatus == Status.Up)
                {
                    elevator.ExternalUpStairs.Add(requestFloor.Id);
                    if (!elevator.InternalUpStairs.Contains(requestFloor.Id))
                    {
                        elevator.UpStairs.Add(requestFloor.Id);
                    }
                }
                else
                {
                    elevator.ExternalDownStairs.Add(requestFloor.Id);
                    if (!elevator.InternalDownStairs.Contains(requestFloor.Id))
                    {
                        elevator.DownStairs.Add(requestFloor.Id);
                    }
                }
            }
        }

        public static void ReleaseUnservedRequests(this Elevator elevator)
        {
            List<Guid> toRelease = new List<Guid>();
            lock (elevator.LockObj)
            {
                foreach (var requestId in elevator.ExternalRequestIds)
                {
                    var request = GetActiveRequest(requestId);
                    if (request == null)
                    {
                        toRelease.Add(requestId);
                        continue;
                    }
                    bool served = !elevator.ExternalUpStairs.Contains(request.RequestFloor.Id)
                        && !elevator.ExternalDownStairs.Contains(request.RequestFloor.Id);
                    if (served)
                    {
                        toRelease.Add(requestId);
                        continue;
                    }

                    int thisCost = elevator.EstimateCost((request.RequestFloor.Id, request.RequestFloor.FloorStatus));
                    int bestCost = thisCost;
                    Elevator bestElevator = elevator;

                    foreach (var e in ElevatorController.elevators)
                    {
                        if (e == elevator)
                        {
                            continue;
                        }
                        int cost = e.EstimateCost((request.RequestFloor.Id, request.RequestFloor.FloorStatus));
                        if (cost < bestCost)
                        {
                            bestCost = cost;
                            bestElevator = e;
                        }
                    }
                    if (bestElevator != elevator && bestCost < thisCost - ElevatorController.delayTime)
                    {
                        toRelease.Add(requestId);
                        ReassignRequest(requestId, bestElevator.Id);
                    }
                }
                foreach (var id in toRelease)
                {
                    elevator.ExternalRequestIds.Remove(id);
                }
            }
        }

        public static void ReleaseAllExternalRequests(this Elevator elevator) 
        {
            List<Guid> toRelease = new List<Guid>();
            lock (elevator.LockObj)
            {
                foreach (var requestId in elevator.ExternalRequestIds)
                {
                    var request = GetActiveRequest(requestId);
                    if (request != null)
                    {
                        Elevator bestElevator = null;
                        int minCost = int.MaxValue;
                        foreach (var e in ElevatorController.elevators)
                        {
                            if (e == elevator || e.IsFatal)
                            {
                                continue;
                            }
                            int cost = e.EstimateCost((request.RequestFloor.Id, 
                                request.RequestFloor.FloorStatus));
                            if (cost < minCost)
                            {
                                minCost = cost;
                                bestElevator = e;
                            }
                        }
                        if (bestElevator != null)
                        {
                            ReassignRequest (requestId, bestElevator.Id);
                        }
                    }
                    toRelease.Add(requestId);
                }
                foreach (var id in toRelease)
                {
                    int releaseId = activeRequests[id].RequestFloor.Id;
                    bool contained = elevator.InternalUpStairs.Contains(releaseId)
                        || elevator.InternalDownStairs.Contains(releaseId);
                    elevator.UpStairs.RemoveWhere(req =>
                    req == releaseId && !contained);
                    elevator.DownStairs.RemoveWhere(req =>
                    req == releaseId && !contained);
                    elevator.ExternalRequestIds.Remove(id);
                }
                elevator.ExternalUpStairs.Clear();
                elevator.ExternalDownStairs.Clear();
                elevator.ExternalStatusMap.Clear();
            }
        }
    }
}
