# The riders are let go up a little after the car: on their screens the car is behind by as much.
execute if entity @s[tag=arnis.lift_ns] positioned ~-2 ~2.5 ~-1.5 as @a[dx=3,dy=4,dz=2,gamemode=!spectator] at @s run function arnis:lift_jp/ride_up
execute if entity @s[tag=arnis.lift_ew] positioned ~-1.5 ~2.5 ~-2 as @a[dx=2,dy=4,dz=3,gamemode=!spectator] at @s run function arnis:lift_jp/ride_up
