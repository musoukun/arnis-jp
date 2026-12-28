execute if entity @s[tag=arnis.lift_ns] positioned ~-2 ~4.2 ~-1.5 if entity @a[tag=arnis.lift_lost,dx=3,dy=3,dz=2] run return 0
execute if entity @s[tag=arnis.lift_ew] positioned ~-1.5 ~4.2 ~-2 if entity @a[tag=arnis.lift_lost,dx=2,dy=3,dz=3] run return 0
execute if entity @s[tag=arnis.lift_ns] positioned ~-2 -2000 ~-1.5 as @a[tag=arnis.lift_lost,dx=3,dy=4000,dz=2] positioned as @s run tag @s add arnis.lift_back
execute if entity @s[tag=arnis.lift_ew] positioned ~-1.5 -2000 ~-2 as @a[tag=arnis.lift_lost,dx=2,dy=4000,dz=3] positioned as @s run tag @s add arnis.lift_back
tp @a[tag=arnis.lift_back] ~ ~4.61 ~
tag @a remove arnis.lift_back
