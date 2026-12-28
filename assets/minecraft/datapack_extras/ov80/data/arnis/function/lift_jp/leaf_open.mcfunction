# A leaf of this floor's doors (its floor), or of the car's on that side (-1 in front, -2 behind).
execute unless score @s arnis.lift_f = #l_f arnis unless score @s arnis.lift_f = #l_leaf arnis run return 0
scoreboard players set @s arnis.lift_s 1
data merge entity @s {start_interpolation:0,interpolation_duration:16}
data modify entity @s transformation.translation[0] set from entity @s data.open
