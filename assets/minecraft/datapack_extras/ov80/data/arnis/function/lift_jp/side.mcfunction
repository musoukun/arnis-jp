# Which side of the car this floor's doors are on: 1 when they are behind it.
scoreboard players set #l_back arnis 0
execute as @e[type=marker,tag=arnis.lift_floor,tag=arnis.lift_back] if score @s arnis.lift = #l_id arnis if score @s arnis.lift_f = #l_f arnis run scoreboard players set #l_back arnis 1
