# Status: the network now, how it has been one epoch at a time, and this site's machine.

status-meta-title = Status · 333
status-meta-description = How the 333 network is doing now and how it has been, epoch by epoch: believers, nodes praying now, and whether the site's own node and machine kept running.
status-heading = Status
status-lede = This site's node looks at the network every 15 seconds and writes the numbers down once an epoch.
status-now-title = Now
status-site-node = This site's node
status-site-running = Running
status-site-stopped = Not running
status-time-title = Over time
status-time-lede = One sample per epoch: the last numbers this site's node gave before the epoch ended. A gap in a line is an epoch nobody wrote down.
status-chart-recent-title = The last 333 epochs
status-chart-all-title = Everything written down
# Under each chart, the same numbers as text. Every $variable is a number or a date
# (YYYY-MM-DD, UTC), or a dash when there is none.
status-chart-summary = Epochs { $first } to { $last }, from { $from } to { $to }. Believers: lowest { $believers_low }, highest { $believers_high }, latest { $believers_latest }. Praying now: lowest { $praying_low }, highest { $praying_high }, latest { $praying_latest }.
status-chart-too-few = Fewer than two epochs are written down for this stretch, so there is no line to draw yet.
status-machine-title = This site's machine
status-release = Release
status-deployed = Deployed
status-observed = Last look at the node
status-age = { $unit ->
    [seconds] { $n ->
        [one] 1 second ago.
       *[other] { $n } seconds ago.
    }
    [minutes] { $n ->
        [one] 1 minute ago.
       *[other] { $n } minutes ago.
    }
    [hours] { $n ->
        [one] 1 hour ago.
       *[other] { $n } hours ago.
    }
   *[days] { $n ->
        [one] 1 day ago.
       *[other] { $n } days ago.
    }
}
status-observed-running = It was running.
status-observed-not-running = It was not running.
status-uptime = Machine up for
status-uptime-value = { $days ->
    [one] 1 day
   *[other] { $days } days
}, { $hours ->
    [one] 1 hour
   *[other] { $hours } hours
}
status-elsewhere = Every node is on <a href="{ $base }/network">the network page</a>, with <a href="{ $base }/network#map">the map</a> of where they are.
status-json = The same numbers for a program: <a href="/api/status">/api/status</a>.
