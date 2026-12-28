execute if score @s arnis.lift_s matches 0 run return 0
scoreboard players set @s arnis.lift_s 0
data merge entity @s {start_interpolation:0,interpolation_duration:16}
data modify entity @s transformation.translation[0] set from entity @s data.shut
