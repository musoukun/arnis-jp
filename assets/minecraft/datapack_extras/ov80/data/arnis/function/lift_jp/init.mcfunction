# The world is written without scores, so a part reads them from its data when first seen.
execute store result score @s arnis.lift run data get entity @s data.lift
execute store result score @s arnis.lift_f run data get entity @s data.floor
execute store result score @s arnis.lift_y run data get entity @s data.y 10000
scoreboard players set @s arnis.lift_q 0
scoreboard players set @s arnis.lift_s 0
scoreboard players set @s arnis.lift_d 0
tag @s remove arnis.lift_new
execute if entity @s[type=item_display,tag=arnis.lift_car] at @s run function arnis:lift_jp/seat
