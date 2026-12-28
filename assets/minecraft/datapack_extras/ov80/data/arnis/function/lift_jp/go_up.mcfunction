scoreboard players set @s arnis.lift_d 1
scoreboard players set @s arnis.lift_s 3
scoreboard players set @s arnis.lift_t 0
data modify entity @s teleport_duration set value 7
scoreboard players set @s arnis.lift_y 99999999
# The floor under the riders stays until the car comes back down. The others are out of its way.
execute at @e[type=marker,tag=arnis.lift_floor] if score @n[type=marker,tag=arnis.lift_floor,distance=..0.1] arnis.lift = #l_id arnis unless score @n[type=marker,tag=arnis.lift_floor,distance=..0.1] arnis.lift_f = #l_f arnis run function arnis:lift_jp/floor_off
function arnis:lift_jp/signs
